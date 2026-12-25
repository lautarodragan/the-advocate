.segment "LOOSE_pano"
.a8
.i16

; --- the panorama -----------------------------------------------------------
;
; RM2k's parallax background, for the maps whose panorama the converter gave
; a layer of its own —see `Way` in Wally's `background::panorama`, which
; decides it map by map—: in mode 3 it is BG2, where the layer above the hero
; would be, at 4 bits; in mode 1 it is BG3, behind everything, at 2 bits, and
; the map goes at 4. A map whose panorama is baked into its background, or
; never seen, is a map without one here. `panorama.rs` in rm2k-snes-mapdata
; writes `pano_table`.
;
; **How it moves is `Game_Map::Parallax`**, in RM2k's units:
;
; * one that loops on an axis moves half as much as RM2k's camera, plus what
;   it scrolled on its own: `pan_x` there, in 1/32 px, starts at the camera's
;   position and `ScrollRight` adds what the camera moves; `Update` adds
;   -(1 << speed) every frame;
; * one that does not loop goes from its first pixel to its last as RM2k's
;   camera goes from one edge of the map to the other: `ResetPositionX`, which
;   is `min(w, pano - 320) * camera / w`.
;
; **RM2k's camera is not the console's.** RM2k shows 320x240 and the console
; 256x224, and both follow the hero, so what the console shows is a piece
; of what RM2k shows. The panorama is placed as RM2k places it **behind its
; own camera**, and then shifted by how far the console's camera is from
; that one: that way it sits behind the map exactly where it sits in RM2k,
; and a capture of the original lines up with the console's piece of it.
;
; **The layer is a ring.** A panorama is 640 pixels wide and the tilemap 512,
; so it does not fit whole: the console keeps a running position —`PANO_UX`,
; which wraps where both the 512 of the tilemap and the panorama's width wrap,
; their least common multiple— and writes it to the scroll register as it is.
; The tilemap holds the 64 columns and 32 rows around it, and each frame one
; column and one row at most are written as they come into view, like the
; map's: see `stream_map`. They are built outside the vblank, into
; `PANO_STRIP_*`, and `pano_vblank` uploads them.
;
; Everything here is reached with `jsl` and goes back with `rtl`.

; The state, in far RAM. A word per axis goes across first and down after, so that one routine does
; both with Y at 0 or 2.
.pushseg
.segment "FARBSS"
PANO_ON: .res $EA            ; 0, or the mode the map shows its panorama in
; Nonzero while `pano_live` has `pano_fill` build the ring into
; `LZ2_BUFFER` instead of uploading it row by row. A word: `pano_fill`
; reads it with A at sixteen bits.
PANO_LIVE: .res 2
.ifdef landed_panoramas
; The ticks the picture a page that jumped here asked for still waits, 0 if
; none does, and which it is: see `pano_ask`.
PANO_LATE: .res 1
PANO_LATE_IMG: .res 1
.endif
.popseg
PANO_WAS1  = PANO_ON + $01            ; whether the PPU is in mode 1 because of one
PANO_ENT   = PANO_ON + $02            ; the map's record, an offset into pano_table
PANO_AX    = PANO_ON + $04            ; what it scrolled on its own, 1/32 px, a word per axis
PANO_UX    = PANO_ON + $08            ; the running position
PANO_OX    = PANO_ON + $0C            ; where in the panorama the screen starts
PANO_WX    = PANO_ON + $10            ; the running position over 8 the ring was filled for
PANO_COLV  = PANO_ON + $14            ; the VRAM word of the column waiting, 0 none
PANO_ROWV  = PANO_ON + $16            ; and of the row
PANO_T     = PANO_ON + $18            ; four words of scratch
PANO_STRIP_COL = PANO_ON + $20        ; a column of the ring: 32 entries
PANO_STRIP_ROW = PANO_ON + $60        ; a row: 64 entries
; And, since 2026-10-05, for `ChangePBG`, the saved
; game and BG1 under the window: how it loops and scrolls now, which starts
; as the record says and an
; `OP_PANORAMA` changes. `PANO_AX`, `PANO_FLAGS`, `PANO_AUTO` and `PANO_IMG` go in the
; saved game —see `save_table`—, as RM2k saves its panorama's position and
; its `ChangeBG`.
PANO_FLAGS = PANO_ON + $E0            ; bit 0: it loops across; bit 1: down
PANO_AUTO  = PANO_ON + $E1            ; what it scrolls on its own each frame, a word per axis
PANO_IMG   = PANO_ON + $E5            ; which of the map's records it shows, from its first: see `pano_image`
PANO_KEEP  = PANO_ON + $E6            ; set by `load_game`: the next `pano_find` keeps the above
PANO_HDMA  = PANO_ON + $E7            ; `HDMA_ABOVE_BG1` in a map whose cells above the hero are BG1 1, else 0
PANO_BASE  = PANO_ON + $E8            ; the map's first record, an offset into pano_table
PANO_END   = PANO_ON + $EA
P_AUTO = PANO_AUTO & $FFFF
P_FLAGS = PANO_FLAGS & $FFFF
.assert PANO_END <= PANO_ON + $EA, error, "the panorama's state overflows its block"
.assert PANO_IMG = PANO_AUTO + 4, error, "save_table saves PANO_FLAGS, PANO_AUTO and PANO_IMG in one run"
; With the data bank at $7E, as `pano_tick` runs.
P_AX   = PANO_AX & $FFFF
P_UX   = PANO_UX & $FFFF
P_OX   = PANO_OX & $FFFF
P_WX   = PANO_WX & $FFFF
P_T    = PANO_T & $FFFF
P_SCOL = PANO_STRIP_COL & $FFFF
P_SROW = PANO_STRIP_ROW & $FFFF

; The fields of a `pano_table` record: see `panorama.rs`. The ones that go
; by axis are across and down, a word each.
PT_MAP     = 0
PT_MODE    = 2
PT_FLAGS   = 3
PT_AUTO    = 4
PT_SIZE    = 8
PT_NUM     = 12
PT_DEN     = 16
PT_LCM     = 20
PT_CELLS   = 24
PT_TILEMAP = 28
PT_TILES   = 32
PT_BYTES1  = 36
PT_VRAM1   = 38
PT_BYTES2  = 40
PT_VRAM2   = 42
PT_VRAM_MAP = 44
PT_BACKDROP = 46
PT_BG3SC   = 48
PT_BG34NBA = 49
PT_RM_MAX  = 50
PT_PAL     = 54                 ; in a map that swaps pictures: its colours,
PT_PAL_AT  = 57                 ; the entry they go to
PT_PAL_N   = 58                 ; and how many
PT_IMAGES  = 60                 ; in the first record, how many it has

; `OP_PANORAMA`'s picture that keeps the one there is.
PANO_KEEP_IMAGE = $FF

; A cartridge that shows no panorama does not get `pano_table` from the
; converter, so that its `.inc` stays the one it always was: it gets an empty
; one here, and every map comes out without a panorama.
.ifndef pano_table
PANO_STRIDE = 64
LZ2_CAP_PANORAMA = 0
pano_table:
    .word $FFFF
.endif

; `ChangePBG`, from `op_panorama`: the loops in A, and the two steps it
; scrolls on its own and the picture after them in the bytecode, at
; `[code_ptr], y`. A map that does not show its panorama keeps nothing.
; Leaves Y past them.
.proc pano_change
.a8
.i16
    pha
    lda f:PANO_ON
    bne on
    pla
    iny
    iny
    iny
    iny
.ifdef paint_swaps
    lda f:PAINT_ON
    beq not_painted
    lda f:pure_running          ; as below
    bne own_painting
    jsl f:compar_owe + FAST
own_painting:
    lda [code_ptr], y
    iny
    phy
    jsl f:paint_swap            ; a painted map's painting: see painted.s
    ply
    rtl
not_painted:
.endif
    iny
    rtl
on:
    pla
.ifdef landed_panoramas
    sta f:PANO_T                ; its bit 2, for `pano_ask`
    and #<~PANO_LANDED
.endif
    sta f:PANO_FLAGS
    ; Someone else's `ChangePBG` is what a pure parallel sets: it owes it
    ; its run, to set its own back. Not the pure one's own, which would
    ; wake itself every frame. See `pure_due`.
    lda f:pure_running
    bne own
    jsl f:compar_owe + FAST
own:
    rep #$20
.a16
    lda [code_ptr], y
    sta f:PANO_AUTO
    iny
    iny
    lda [code_ptr], y
    sta f:PANO_AUTO + 2
    iny
    iny
    sep #$20
.a8
    ; And the picture: see `pano_image`.
    lda [code_ptr], y
    iny
    phy
.ifdef landed_panoramas
    jsl f:pano_ask
.else
    jsl f:pano_image
.endif
    ply
    rtl
.endproc

.ifdef landed_panoramas
; The picture in A, from `pano_change`, which left the loops in PANO_T: in a
; cartridge with a page that asks for one after jumping to the map. **With
; the screen on, that page's waits for the next tick's pages**, and one they
; ask for goes in its place: the destination's own parallel page may name
; another every frame. The Frozen World's battle does, by the party's
; switches, a tick after the encounter names its own; RM2k shows the first
; for a frame, and here each one is the layer off for some vblanks and the
; main loop held fifteen frames, see `pano_live`. Behind the black it goes up
; at once, as any other. A8, I16.
PANO_LANDED = 4                 ; the bit of `OP_PANORAMA`'s loops
.proc pano_ask
.a8
.i16
    cmp #PANO_KEEP_IMAGE
    beq kept
    pha
    lda f:PANO_T
    and #PANO_LANDED
    beq now
    lda f:brightness
    beq now
    pla
    sta f:PANO_LATE_IMG
    lda #2                      ; this tick's `pano_late` and the next one's
    sta f:PANO_LATE
kept:
    rtl
now:
    lda #0
    sta f:PANO_LATE             ; the one waiting, if any, will not be seen
    pla
    jml f:pano_image
.endproc

; The one waiting, from `pano_tick`, which runs after each tick's pages. A8,
; I16.
.proc pano_late
.a8
.i16
    lda f:PANO_LATE
    beq none
    dec a
    sta f:PANO_LATE
    bne none
    lda f:PANO_LATE_IMG
    jsl f:pano_image
none:
    rts
.endproc
.endif

.ifdef ground4_maps
; A map with its ground at 4 bits and nothing in BG3: one whose tiles do not
; fit VRAM at 8, which the converter lists in `ground4_maps` —see `four_bits`
; in Wally's `map.rs`—. Its tiles, its palettes and the palette in each of its
; cells come in what every map loads; what the console does for it is the
; mode: `ground4_ppu` and the objects' step up, `oam_step_of_frame`.
.pushseg
.segment "FARBSS"
GROUND4_ON: .res 1              ; 1 on one: from `ground4_find`
.popseg

; Whether the map being entered is one, with `map_current` set: from
; `pano_find`. A8, I16; X is spent.
.pushseg
.segment "FAR4"
.proc ground4_find
.a8
.i16
    ldx #0
other:
    rep #$20
.a16
    lda f:ground4_maps, x
    inx
    inx
    cmp #$FFFF
    beq none
    cmp map_current
    bne other
    sep #$20
.a8
    lda #1
    bra found
none:
    sep #$20
.a8
    lda #0
found:
    sta f:GROUND4_ON
    rtl
.endproc

; The PPU for one: mode 1, the map and the characters on the main screen,
; and nothing in BG3. From `pano_ppu`, with the carry set if the map is one.
.proc ground4_ppu
.a8
.i16
    clc
    lda f:GROUND4_ON
    beq off
    lda #$01
    sta BGMODE
    sta f:PANO_WAS1
    lda #$13                    ; BG1, BG2 and the sprites
    sta TM
    sec
off:
    rtl
.endproc
.popseg
.endif

; Looks the map being entered up in `pano_table`, with `map_current` set: its
; record, and what scrolls on its own back to zero, which is what entering a
; map does in RM2k; and how it loops and scrolls as the map says, which
; undoes a `ChangePBG` of the map before (`ClearChangedBG`). Unless a saved
; game was just loaded —`PANO_KEEP`—: then all of that is the saved game's.
; Before the load: `load_above` and `fill_window` ask.
.proc pano_find
.a8
.i16
    php
.ifdef ground4_maps
    jsl f:ground4_find
.endif
    rep #$30
.a16
    ldx #0
other:
    lda f:pano_table + PT_MAP, x
    cmp #$FFFF
    beq none
    cmp map_current
    beq found
    txa
    clc
    adc #PANO_STRIDE
    tax
    bra other
none:
    sep #$20
.a8
.ifdef paint_swaps
    ; A painted map's painting is `PANO_IMG` too: its first, but in a saved
    ; game just loaded. `paint_find` comes after this and takes it.
    lda f:PANO_KEEP
    bne painting_kept
    lda #0
    sta f:PANO_IMG
painting_kept:
.endif
    lda #0
    sta f:PANO_ON
    sta f:PANO_KEEP
.ifdef veil_maps
    sec
    jsl f:veil_find             ; no veil either: veil.s
.endif
    plp
    rtl
.a16
found:
    txa
    sta f:PANO_BASE
    sta f:PANO_ENT
    lda #0
    sta f:PANO_COLV
    sta f:PANO_ROWV
.ifdef landed_panoramas
    sta f:PANO_LATE             ; and PANO_LATE_IMG: none waits on a new map
    .assert PANO_LATE_IMG = PANO_LATE + 1, error, "pano_find clears both as a word"
.endif
    sep #$20
.a8
    lda f:PANO_KEEP
    bne kept
    rep #$20
.a16
    lda #0
    sta f:PANO_AX
    sta f:PANO_AX + 2
    lda f:pano_table + PT_AUTO, x
    sta f:PANO_AUTO
    lda f:pano_table + PT_AUTO + 2, x
    sta f:PANO_AUTO + 2
    sep #$20
.a8
    lda f:pano_table + PT_FLAGS, x
    sta f:PANO_FLAGS
    ; Its first picture: `ClearChangedBG` undoes a `ChangePBG` too.
    lda #0
    sta f:PANO_IMG
    bra mode
kept:
    ; The picture the saved game left: see `pano_at`.
    lda f:PANO_IMG
    jsl f:pano_at
mode:
    lda #0
    sta f:PANO_KEEP
    lda f:pano_table + PT_MODE, x
    sta f:PANO_ON
.ifdef veil_maps
    clc
    jsl f:veil_find             ; whether it is a veil: veil.s
.endif
    plp
    rtl
.endproc

; The PPU for the map: mode 1 and BG3 if its panorama goes there, and mode 3
; back if the one before was. From `ppu_init` —which every return to the map
; goes through— and at the end of loading one. A map without a panorama after
; another without one writes nothing. In `FAR4`: FAR2 is full on the test game's
; `study`.
.pushseg
.segment "FAR4"
.proc pano_ppu
.a8
.i16
    php
    phb
    pea $0000
    plb
    plb
    lda f:PANO_ON
    cmp #1
    bne not_one
    lda #$01
    sta BGMODE
    lda #$17                    ; BG1, BG2, BG3 and the sprites
    sta TM
    rep #$20
.a16
    lda f:PANO_ENT
    tax
    sep #$20
.a8
    lda f:pano_table + PT_BG3SC, x
    sta BG3SC
    lda f:pano_table + PT_BG34NBA, x
    sta BG34NBA
    lda #1
    sta f:PANO_WAS1
    bra done
not_one:
.ifdef veil_bg3_maps
    ; A panorama in BG2 under a veil in BG3 is mode 1 too, with BG3 the
    ; veil's, off the main screen until it is up: see veil.s.
    cmp #3
    bne not_veiled
    rep #$20
.a16
    lda f:PANO_ENT
    tax
    sep #$20
.a8
    lda f:pano_table + PT_FLAGS, x
    and #VEIL_BG3_FLAG
    beq not_veiled
    lda #$01
    sta BGMODE
    lda #$13                    ; BG1, BG2 and the sprites
    sta TM
    lda f:pano_table + PT_BG3SC, x
    sta BG3SC
    lda f:pano_table + PT_BG34NBA, x
    sta BG34NBA
    lda #1
    sta f:PANO_WAS1
    bra done
not_veiled:
.endif
.ifdef paint_table
    ; A painted map is mode 1 too, with BG1 the painting and no BG3: see
    ; painted.s.
    lda f:PAINT_ON
    beq not_painted
    lda #$01
    sta BGMODE
    lda #$13                    ; BG1, BG2 and the sprites
    sta TM
    lda #1
    sta f:PANO_WAS1
    bra done
not_painted:
.endif
.ifdef shade_maps
    ; A map with shades is mode 1 too, with BG3 the shades': see shade.s.
    jsl f:shade_ppu
    bcc not_shaded
    lda #1
    sta f:PANO_WAS1
    bra done
not_shaded:
.endif
.ifdef ground4_maps
    ; And one with its ground at 4 bits, with nothing in BG3.
    jsl f:ground4_ppu
    bcs done
.endif
    lda f:PANO_WAS1
    beq done
    lda #0
    sta f:PANO_WAS1
    lda #$03
    sta BGMODE
    lda #$13
    sta TM
done:
    ; And BG1 under the message window, in a flattened map: its cells above
    ; the hero are BG1 priority 1, in front of the window, which is BG2. The
    ; mask is the objects' —window 1, edge to edge, on the window's lines—,
    ; which channel 6 writes to W12SEL as channel 3 writes it to WOBJSEL:
    ; see `build_hdma`. Any other map, as always: only the objects.
    lda #0
    sta f:PANO_HDMA
    lda #$10
    sta TMW
    lda f:PANO_ON
    cmp #3
    bne no_bg1
    rep #$20
.a16
    lda f:PANO_ENT
    tax
    sep #$20
.a8
    lda f:pano_table + PT_FLAGS, x
    and #$04
    beq no_bg1
    lda #HDMA_ABOVE_BG1
    sta f:PANO_HDMA
    lda #$11
    sta TMW
no_bg1:
.ifdef paint_table
    ; And a painted map, whose cells in front of the hero are BG1 priority 1
    ; as a flattened map's, in front of the window.
    lda f:PAINT_ON
    beq no_paint
    lda #HDMA_ABOVE_BG1
    sta f:PANO_HDMA
    lda #$11
    sta TMW
no_paint:
.endif
    plb
    plp
    rtl
.endproc
.popseg

; Mode 3 for a screen that opens over the map or the title: they all draw in
; mode 3, and `back_to_map` puts mode 1 back through `ppu_init`. And no mask on BG1: the
; HDMA is off and W12SEL stays as its last line left it. And no color math:
; a translucent picture or the hero's feet in a bush —`pic_blend`— leave it
; on, and the screens' own objects in palettes 4 to 7 —the shop's arrows—
; would be mixed with their layers. The map's next vblank puts it back.
.proc pano_mode3
.a8
.i16
    lda #$30                    ; color math off, as `ppu_reset` leaves it
    sta f:CGWSEL
    lda #0
    sta f:CGADSUB
    sta f:TS
.ifdef bush_window_maps
    sta f:WOBJSEL               ; nor the hero's bush's window: bush_window.s
.endif
    lda f:PANO_HDMA
    beq no_bg1
    lda #$10
    sta f:TMW
    lda #0
    sta f:W12SEL
no_bg1:
    ; **Mode 3 whatever the map was**: not only after a panorama or a
    ; painted map in mode 1. A title of four bits leaves mode 1 too —see
    ; `title.s`— and clears `PANO_ON`, so the slot screen opened from it
    ; read its 8bpp cursor, on BG1, as 4bpp: a few brown bits around "File
    ; 1" (Desert Nightmare, 2026-11-20). Until that day it was written only
    ; with `PANO_ON` at 1 or a painted map on.
    lda #$03
    sta f:BGMODE
    rtl
.endproc

; The panorama's tiles to VRAM, and in mode 1 the backdrop's colour: from
; `load_above`, with the screen off, which is what every load and every
; return from a screen goes through; and from `pano_image`, for a
; `ChangePBG` that swaps the picture. In mode 3 its palettes came as the
; layer above's; in mode 1, inside the background's.
;
; The tiles travel as an LZ2 stream —since 2026-11-16; until then they
; were raw, a DMA from the ROM— and are decompressed into `LZ2_BUFFER`,
; from where the two stretches go up by DMA. `load_above` already uses
; that buffer, and its callers rebuild what lives there afterwards;
; `pano_image` does it itself. The stream may be in the `.msu`:
; `lz2_decompress` reads it there.
.assert LZ2_BUFFER + LZ2_CAP_PANORAMA <= ANIM_DRAWINGS, error, "a panorama's tiles would overwrite the ChipSet animation's drawings"
.proc pano_load
.a8
.i16
    lda f:PANO_ON
    bne on
    rtl
on:
    php
    phb
    pea $0000
    plb
    plb
    ldy #.loword(LZ2_BUFFER)
    jsl f:pano_unpack
    rep #$20
.a16
    lda f:PANO_ENT
    tax
    sep #$20
.a8
    lda #$80
    sta VMAIN
    lda #^LZ2_BUFFER
    sta A1B0
    lda #$01
    sta DMAP0                   ; two registers, word by word
    lda #$18
    sta BBAD0
    rep #$20
.a16
    lda f:pano_table + PT_VRAM1, x
    sta VMADDL
    lda #.loword(LZ2_BUFFER)
    sta A1T0L
    lda f:pano_table + PT_BYTES1, x
    sta DAS0L
    sep #$20
.a8
    lda #$01
    sta MDMAEN
    ; The second stretch, if there is one: a DMA of zero bytes moves 65536.
    ; The channel's address is already past the first.
    rep #$20
.a16
    lda f:pano_table + PT_BYTES2, x
    beq no_second
    sta DAS0L
    lda f:pano_table + PT_VRAM2, x
    sta VMADDL
    sep #$20
.a8
    lda #$01
    sta MDMAEN
no_second:
    rep #$20
.a16
    lda f:pano_table + PT_BACKDROP, x
    cmp #$FFFF
    beq no_backdrop
    sep #$20
.a8
    stz CGADD
    sta CGDATA
    xba
    sta CGDATA
no_backdrop:
    sep #$20
.a8
    jsl f:pano_colors
    plb
    plp
    rtl
.endproc

; --- where it is -------------------------------------------------------------

; Where in the panorama the console's screen starts on axis Y —0 across, 2
; down—, into `PANO_T`; X is the record's offset plus Y, for its fields. With
; the data bank at $7E and A and the indices at sixteen bits. It is
; `Game_Map::Parallax`: see the top.
.proc pano_where
.a16
.i16
.ifdef veil_maps
    ; A veil goes with the screen, wherever its `OP_VEIL` put it: veil.s.
    phx
    lda f:PANO_ENT
    tax
    lda f:pano_table + PT_FLAGS, x
    plx
    and #VEIL_FLAG              ; after the `plx`, which leaves N and Z of X
    beq not_veil
    jsl f:veil_where_far
    rts
not_veil:
.endif
    ; RM2k's camera: the hero nine cells from the left of its screen and
    ; seven from the top —`Game_Player::GetDefaultPanX`, which is half the
    ; screen in cells, rounded up, less one—, plus the pan, and inside the
    ; map.
    lda hero_x, y
    clc
    adc pan_px, y
    cpy #0
    bne down
    sec
    sbc #(9 * 16)
    bra centred
down:
    sec
    sbc #(7 * 16)
centred:
    bpl not_before
    lda #0
not_before:
    cmp f:pano_table + PT_RM_MAX, x
    bcc inside
    lda f:pano_table + PT_RM_MAX, x
inside:
    sta P_T + 2                 ; RM2k's camera
    ; Whether it loops is `PANO_FLAGS`, which a `ChangePBG` changes: bit 0
    ; across, bit 1 down.
    lda P_FLAGS
    cpy #0
    beq across
    and #$0002
    bra looped
across:
    and #$0001
looped:
    beq not_looped
    ; Looping: half the camera plus what it scrolled, in 1/32 px.
    lda P_AX, y
    lsr a
    lsr a
    lsr a
    lsr a
    lsr a
    sta P_T + 4                 ; the whole pixels it scrolled
    lda P_T + 2
    and #1
    asl a
    asl a
    asl a
    asl a                       ; the camera's half pixel, in 1/32
    sta P_T
    lda P_AX, y
    and #31
    clc
    adc P_T
    cmp #32                     ; the carry is the whole pixel the halves add
    lda P_T + 4                 ; `lda` keeps it
    adc #0
    sta P_T
    lda P_T + 2
    lsr a
    clc
    adc P_T
    bra wrap
not_looped:
    lda f:pano_table + PT_DEN, x
    beq still
    ; num * camera / den, exact: a 32-bit product and a long division.
    jsr pano_mul_div
    bra wrap
still:
    ; It does not move with the camera, and stays where it is: at 0 as the
    ; map starts, and where it was scrolled to if a `ChangePBG` stopped its
    ; loop —RM2k keeps `pan_x` until the camera moves, and on these maps
    ; it does not—.
    lda P_AX, y
    lsr a
    lsr a
    lsr a
    lsr a
    lsr a
wrap:
    ; Plus how far the console's camera is from RM2k's, and inside the
    ; panorama: what it adds is less than a width.
    clc
    adc camera_x, y
    sec
    sbc P_T + 2
    sta P_T
other_lap:
    lda P_T
    cmp f:pano_table + PT_SIZE, x
    bcc fits
    sbc f:pano_table + PT_SIZE, x
    sta P_T
    bra other_lap
fits:
    rts
.endproc

; `num * P_T+2 / den` of the record's axis at X, into A: the product in 32
; bits by shifting and adding, and the quotient by shifting and subtracting.
; Neither goes past sixteen bits —the quotient is under `num`, a panorama's
; width— but the product does. Once per frame per axis; keeps X and Y.
.proc pano_mul_div
.a16
.i16
    phy
    phx
    lda f:pano_table + PT_NUM, x
    sta P_T + 4                 ; the multiplier, shifted out from the top
    lda #0
    sta P_T + 6                 ; the product: high word here, low in Y
    tay
    ldx #16
mul:
    tya
    asl a
    tay
    rol P_T + 6
    asl P_T + 4
    bcc no_add
    tya
    clc
    adc P_T + 2
    tay
    lda P_T + 6
    adc #0
    sta P_T + 6
no_add:
    dex
    bne mul
    plx
    ; Over `den`: the low word shifts into the quotient, the remainder
    ; builds up in the high one.
    sty P_T + 4
    ldy #16
div:
    asl P_T + 4
    rol P_T + 6
    lda P_T + 6
    sec
    sbc f:pano_table + PT_DEN, x
    bcc not_yet
    sta P_T + 6
    inc P_T + 4
not_yet:
    dey
    bne div
    lda P_T + 4
    ply
    rts
.endproc

; One frame: the scroll it does on its own, where the screen starts on each
; axis, the running position, and the column and row of the ring that came
; into view, built for `pano_vblank`. After `follow_camera`.
.proc pano_tick
.a8
.i16
    lda f:PANO_ON
    bne on
    rtl
on:
.ifdef landed_panoramas
    jsr pano_late
.endif
    php
    phb
    lda #$7E
    pha
    plb
    rep #$30
.a16
    ldy #0
axis:
    tya
    clc
    adc f:PANO_ENT
    tax
    ; What it scrolls on its own, wrapped at the panorama's width in 1/32 px.
    lda P_AUTO, y               ; `PANO_AUTO`, which a `ChangePBG` changes
    beq no_auto
    clc
    adc P_AX, y
    sta P_AX, y
    lda f:pano_table + PT_SIZE, x
    asl a
    asl a
    asl a
    asl a
    asl a
    sta P_T + 4
    lda P_AX, y
    bpl not_under
    clc
    adc P_T + 4
    sta P_AX, y
    bra no_auto
not_under:
    cmp P_T + 4
    bcc no_auto
    sbc P_T + 4
    sta P_AX, y
no_auto:
    jsr pano_where
    ; How far it went from last frame, the shorter way round the panorama.
    lda P_T
    sec
    sbc P_OX, y
    sta P_T + 4                 ; the step, signed
    lda P_T
    sta P_OX, y
    lda f:pano_table + PT_SIZE, x
    lsr a
    sta P_T + 6                 ; half a width
    lda P_T + 4
    bmi back
    cmp P_T + 6
    bcc stepped
    sec
    sbc f:pano_table + PT_SIZE, x
    bra stepped
back:
    eor #$FFFF
    inc a
    cmp P_T + 6
    bcc short_back
    lda P_T + 4
    clc
    adc f:pano_table + PT_SIZE, x
    bra stepped
short_back:
    lda P_T + 4
stepped:
    ; And the running position, wrapped where the ring and the panorama
    ; both wrap. It is unsigned and can go past 32767, so the wrap goes by
    ; the carry and not by the sign.
    sta P_T + 4
    lda P_T + 4                 ; the step's sign: `sta` does not set it
    bmi went_back
    lda P_UX, y
    clc
    adc P_T + 4
    cmp f:pano_table + PT_LCM, x
    bcc wrapped
    sbc f:pano_table + PT_LCM, x
    bra wrapped
went_back:
    lda P_UX, y
    clc
    adc P_T + 4                 ; a negative step: the carry is no borrow
    bcs wrapped
    adc f:pano_table + PT_LCM, x
wrapped:
    sta P_UX, y
    iny
    iny
    cpy #4
    bcs both_axes
    jmp axis
both_axes:

    ; The column first, and the row after, for the ring's columns as they
    ; are after the column's step: the two cross at one cell, and
    ; `pano_vblank` uploads the row last, so the row is the one that has to
    ; be right there. The column, built for the rows before their step, has
    ; there the row that left, which the row covers. Until 2026-12-20 the
    ; row went first, "a column is built for the ring's rows as they are",
    ; and its cell at the new column's slot was the panorama's column that
    ; had just left the ring, uploaded over the column's right one: a
    ; staircase of wrong cells while it scrolled on both axes, which taro
    ; saw in Vampires Dawn's map 66 (`test_carousel.py` in the test game).
    ldy #0
    jsr pano_follow
    bcc no_column
    jsr pano_column
no_column:
    ldy #2
    jsr pano_follow
    bcc no_row
    jsr pano_row
no_row:
    plb
    plp
    rtl
.endproc

; Whether the ring has to take a line on axis Y, and which, in A. The ring
; holds the 64 columns and the 32 rows from `PANO_WX`, which goes after the
; running position over 8 one line a frame at most: what it takes is the line
; on the side it went, the first going back and the last going ahead. If it
; falls further behind it catches up a line a frame, which is what
; `stream_map` does with the map. Carry set if there is a line. Sixteen
; bits, the data bank at $7E.
.proc pano_follow
.a16
.i16
    tya
    clc
    adc f:PANO_ENT
    tax
    lda P_UX, y
    lsr a
    lsr a
    lsr a
    sec
    sbc P_WX, y
    beq none
    ; Wrapped to signed around the ring's period in lines.
    sta P_T
    lda f:pano_table + PT_LCM, x
    lsr a
    lsr a
    lsr a
    sta P_T + 2                 ; the period, in lines
    lsr a
    sta P_T + 4                 ; and half
    lda P_T
    bmi negative
    cmp P_T + 4
    bcc ahead
    bra behind                  ; more than half ahead is behind
negative:
    eor #$FFFF
    inc a
    cmp P_T + 4
    bcc behind
ahead:
    lda P_WX, y
    inc a
    cmp P_T + 2
    bcc ahead_in
    lda #0
ahead_in:
    sta P_WX, y
    ; The ring's last line: 63 columns on, or 31 rows.
    cpy #0
    bne ahead_down
    clc
    adc #63
    bra ahead_wrap
ahead_down:
    clc
    adc #31
ahead_wrap:
    cmp P_T + 2
    bcc ahead_done
    sbc P_T + 2
ahead_done:
    sec
    rts
behind:
    lda P_WX, y
    bne behind_in
    lda P_T + 2
behind_in:
    dec a
    sta P_WX, y
    sec
    rts
none:
    clc
    rts
.endproc

; Line A —in lines of the running position— to the panorama's row or column
; it shows, into A: its remainder over the stretch's cells on axis Y.
.proc pano_content
.a16
.i16
    pha
    tya
    clc
    adc f:PANO_ENT
    tax
    pla
other_lap:
    cmp f:pano_table + PT_CELLS, x
    bcc fits
    sbc f:pano_table + PT_CELLS, x
    bra other_lap
fits:
    rts
.endproc

; `temp` pointed at the panorama's tilemap, and the offset of the cell at
; row `P_T+4`, column `P_T+6` in it, into A: `(row * columns + column) * 2`.
; The hardware multiplies, eight bits by eight: there are not more than 255
; of either.
.proc pano_cell_offset
.a16
.i16
    lda f:PANO_ENT
    tax
    lda f:pano_table + PT_TILEMAP, x
    sta temp
    lda f:pano_table + PT_TILEMAP + 2, x
    sta temp + 2
    sep #$20
.a8
    lda P_T + 4
    sta f:WRMPYA
    lda f:pano_table + PT_CELLS, x
    sta f:WRMPYB                ; eight cycles
    nop
    nop
    nop
    nop
    rep #$20
.a16
    lda f:RDMPYL
    clc
    adc P_T + 6
    asl a
    rts
.endproc

; Builds column A of the ring —in lines of the running position—, with the
; rows the ring holds now, into `PANO_STRIP_COL`, and leaves where it goes in
; `PANO_COLV`. Sixteen bits, the data bank at $7E.
.proc pano_column
.a16
.i16
    sta P_T + 2                 ; the column, in lines
    ldy #0
    jsr pano_content
    sta P_T + 6                 ; its column in the panorama
    lda P_WX + 2
    ldy #2
    jsr pano_content
    sta P_T + 4                 ; the ring's first row's row in the panorama
    jsr pano_cell_offset
    tay
    ; Where it lands in VRAM: the tilemap is two 32x32 screens side by side.
    lda f:PANO_ENT
    tax
    lda P_T + 2
    and #63
    cmp #32
    bcc first_screen
    clc
    adc #($400 - 32)
first_screen:
    clc
    adc f:pano_table + PT_VRAM_MAP, x
    sta P_T                     ; VRAM of row 0 of that column
    ; The ring's rows, starting with the first one's.
    lda P_WX + 2
    and #31
    asl a
    tax                         ; where in the strip
    lda #32
    sta P_T + 2                 ; how many
row:
    lda [temp], y
    sta P_SCOL, x
    inx
    inx
    txa
    and #63
    tax
    ; The next row of the panorama, wrapping at its last.
    phx
    lda f:PANO_ENT
    tax
    inc P_T + 4
    lda P_T + 4
    cmp f:pano_table + PT_CELLS + 2, x
    bcc no_wrap
    stz P_T + 4
    lda P_T + 6
    asl a
    tay                         ; back to the first row's
    bra next
no_wrap:
    tya
    clc
    adc f:pano_table + PT_CELLS, x
    adc f:pano_table + PT_CELLS, x
    tay
next:
    plx
    dec P_T + 2
    bne row
    lda P_T
    sta f:PANO_COLV
    rts
.endproc

; Builds row A of the ring, with the columns the ring holds now, into
; `PANO_STRIP_ROW`, and leaves where it goes in `PANO_ROWV`: its first
; screen's row, the second's being $400 further.
.proc pano_row
.a16
.i16
    sta P_T + 2                 ; the row, in lines
    ldy #2
    jsr pano_content
    sta P_T + 4                 ; its row in the panorama
    lda P_WX
    ldy #0
    jsr pano_content
    sta P_T + 6                 ; the ring's first column's column
    jsr pano_cell_offset
    tay
    lda f:PANO_ENT
    tax
    lda P_T + 2
    and #31
    asl a
    asl a
    asl a
    asl a
    asl a                       ; 32 entries a row
    clc
    adc f:pano_table + PT_VRAM_MAP, x
    sta P_T
    lda P_WX
    and #63
    asl a
    tax
    lda #64
    sta P_T + 2
column:
    lda [temp], y
    sta P_SROW, x
    inx
    inx
    txa
    and #127
    tax
    iny
    iny
    phx
    lda f:PANO_ENT
    tax
    inc P_T + 6
    lda P_T + 6
    cmp f:pano_table + PT_CELLS, x
    bcc no_wrap
    stz P_T + 6
    tya
    sec
    sbc f:pano_table + PT_CELLS, x
    sbc f:pano_table + PT_CELLS, x
    tay                         ; back to the row's first column
no_wrap:
    plx
    dec P_T + 2
    bne column
    lda P_T
    sta f:PANO_ROWV
    rts
.endproc

; The whole ring, with the screen off: from `fill_window`, which every load
; and every jump of the camera goes through. Where the screen starts on each
; axis is the running position, and the ring's 32 rows are built and
; uploaded one by one.
.proc pano_fill
.a8
.i16
    lda f:PANO_ON
    bne on
    rtl
on:
    php
    phb
    lda #$7E
    pha
    plb
    rep #$30
.a16
    ldy #0
axis:
    tya
    clc
    adc f:PANO_ENT
    tax
    jsr pano_where
    lda P_T
    sta P_OX, y
    sta P_UX, y
    lsr a
    lsr a
    lsr a
    sta P_WX, y
    iny
    iny
    cpy #4
    bcc axis
    ; The 32 rows from the window's first, the counter on the stack: P_T is
    ; `pano_row`'s.
    ldy #32
row:
    phy
    lda P_WX + 2
    clc
    adc #32
    sec
    sbc 1, s
    jsr pano_row
    ; Into `LZ2_BUFFER` instead, for `pano_live`, which uploads it in the
    ; vblanks with the screen on.
    lda f:PANO_LIVE
    beq upload
    jsl f:pano_row_keep
    bra kept
upload:
    ; Uploaded now: the screen is off.
    sep #$20
.a8
    pea $0000
    plb
    plb
    lda #$80
    sta VMAIN
    rep #$20
.a16
    lda f:PANO_ROWV
    jsr pano_row_dma
    lda #$7E7E
    pha
    plb
    plb
kept:
    lda #0
    sta f:PANO_ROWV
    ply
    dey
    bne row
    plb
    plp
    rtl
.endproc

; The two halves of the row strip, to the VRAM word in A and $400 further.
; Data bank 0, A sixteen bits, VMAIN already advancing one word.
.proc pano_row_dma
.a16
.i16
    pha
    sta VMADDL
    lda #.loword(PANO_STRIP_ROW)
    sta A1T0L
    lda #64
    sta DAS0L
    sep #$20
.a8
    lda #^PANO_STRIP_ROW
    sta A1B0
    lda #$01
    sta DMAP0
    lda #$18
    sta BBAD0
    lda #$01
    sta MDMAEN
    rep #$20
.a16
    pla
    clc
    adc #$400
    sta VMADDL
    lda #.loword(PANO_STRIP_ROW) + 64
    sta A1T0L
    lda #64
    sta DAS0L
    sep #$20
.a8
    lda #$01
    sta MDMAEN
    rep #$20
.a16
    rts
.endproc

; --- in the vblank -----------------------------------------------------------

; The scroll, and the column and row waiting: from `flush_video`, after the
; map's strips. In mode 3 the scroll is BG2's, written again over the camera
; that `flush_video` just put there; in mode 1, BG3's.
.proc pano_vblank
.a8
.i16
    lda f:PANO_ON
    bne on
    rtl
on:
    php
    cmp #1
    beq bg3
    lda f:PANO_UX
    sta BG2HOFS
    lda f:PANO_UX + 1
    sta BG2HOFS
    rep #$20
.a16
    lda f:PANO_UX + 2
    dec a                       ; the PPU shows line vofs + 1
    sep #$20
.a8
    sta BG2VOFS
    xba
    sta BG2VOFS
.ifdef veil_bg3_maps
    ; And a veil in BG3, where its `OP_VEIL` put it: BG2's is the
    ; panorama's. See veil.s.
    lda f:VEIL_BG3
    beq strips
    lda f:VEIL_X + 2
    sta BG3HOFS
    lda f:VEIL_X + 3
    sta BG3HOFS
    rep #$20
.a16
    lda f:VEIL_Y + 2
    dec a                       ; the PPU shows line vofs + 1
    sep #$20
.a8
    sta BG3VOFS
    xba
    sta BG3VOFS
.endif
    bra strips
bg3:
    lda f:PANO_UX
    sta BG3HOFS
    lda f:PANO_UX + 1
    sta BG3HOFS
    rep #$20
.a16
    lda f:PANO_UX + 2
    dec a
    sep #$20
.a8
    sta BG3VOFS
    xba
    sta BG3VOFS
strips:
    rep #$20
.a16
    lda f:PANO_COLV
    beq no_column
    sep #$20
.a8
    lda #$81                    ; advance 32 words: down the column
    sta VMAIN
    rep #$20
.a16
    lda f:PANO_COLV
    sta VMADDL
    lda #.loword(PANO_STRIP_COL)
    sta A1T0L
    lda #64
    sta DAS0L
    sep #$20
.a8
    lda #^PANO_STRIP_COL
    sta A1B0
    lda #$01
    sta DMAP0
    lda #$18
    sta BBAD0
    lda #$01
    sta MDMAEN
    rep #$20
.a16
    lda #0
    sta f:PANO_COLV
no_column:
    lda f:PANO_ROWV
    beq no_row
    sep #$20
.a8
    lda #$80
    sta VMAIN
    rep #$20
.a16
    lda f:PANO_ROWV
    jsr pano_row_dma
    lda #0
    sta f:PANO_ROWV
no_row:
    ; VMAIN back to one word at a time: the column left it advancing 32,
    ; and what the vblank uploads after this —the poses— does not set it.
    sep #$20
.a8
    lda #$80
    sta VMAIN
    plp
    rtl
.endproc

; In mode 3 the panorama is BG2, and the window's HDMA writes BG2's scroll
; on every stretch: the map's carry the panorama's and not the camera. From
; `flush_video`, after it wrote the camera there.
.proc pano_hdma
.a8
.i16
    lda f:PANO_ON
    cmp #3
    bne done
    rep #$20
.a16
    lda f:PANO_UX
    sta hdma_ofs_map
    lda f:PANO_UX + 2
    dec a
    sta hdma_ofs_map + 2
    sep #$20
.a8
done:
    rtl
.endproc

; --- in bank $C1 ---------------------------------------------------------------

; What is reached only with `jsl` and does not run every frame, in FAR3:
; FAR2, bank $C0, is full in a cartridge with painted maps.
.pushseg
.segment "FAR3"

; Nothing on reset: bsnes starts the WRAM with garbage.
.proc pano_clear
.a8
.i16
    lda #0
    sta f:PANO_ON
    sta f:PANO_WAS1
    sta f:PANO_KEEP
    sta f:PANO_HDMA
    sta f:PANO_LIVE
    sta f:PANO_LIVE + 1
.ifdef paint_table
    sta f:PAINT_ON              ; and a painted map's: see painted.s
.endif
.ifdef ground4_maps
    sta f:GROUND4_ON
.endif
    rtl
.endproc

; `OP_PANORAMA`'s picture, in A, from `pano_change`: if it is another of the
; map's records —see `panorama.rs` in rm2k-snes-mapdata—, it is swapped in:
; its tiles over the ones there are, its colours, the backdrop in mode 1,
; and the whole ring of its tilemap. With the screen black it goes up in
; forced blank; with the screen on, the screen stays on —see `pano_live`—.
; `PANO_KEEP_IMAGE`, the one shown, or one the map does not have, leave
; everything as it is: `Spriteset_Map::ParallaxUpdated` loads a picture only
; when the name changes. What it scrolled on its own stays, inside the new
; picture's width, as `Game_Map::Parallax::Initialize` keeps `pan_x` in RM2k
; 2000. The tint goes over its colours with the map's, in `event_tint`,
; which runs after the interpreter on this same frame. A8, I16; clobbers X
; and Y. What it costs is the ring: see "A `ChangePBG` to another picture"
; in the book's VRAM page.
.proc pano_image
.a8
.i16
    cmp #PANO_KEEP_IMAGE
    beq shown
    cmp f:PANO_IMG
    bne another
shown:
    rtl
another:
    pha
    rep #$20
.a16
    lda f:PANO_BASE
    tax
    sep #$20
.a8
    pla
    cmp f:pano_table + PT_IMAGES, x
    bcs same
    jsl pano_at
    php
    rep #$30
.a16
    ldy #0
axis:
    tya
    clc
    adc f:PANO_ENT
    tax
    lda f:pano_table + PT_SIZE, x
    asl a
    asl a
    asl a
    asl a
    asl a
    sta f:PANO_T                ; the width, in 1/32 px
    tyx
    lda f:PANO_AX, x
inside:
    cmp f:PANO_T
    bcc wrapped
    sbc f:PANO_T
    bra inside
wrapped:
    sta f:PANO_AX, x
    iny
    iny
    cpy #4
    bcc axis
    plp
.a8
    ; With the screen black already —the fade's black ticks— all of it at
    ; once in forced blank, which does not show. With the screen on, in
    ; the vblanks: see `pano_live`.
    lda f:brightness
    bne live
    lda #$80
    sta f:INIDISP               ; what follows writes VRAM by DMA
.if ::MESSAGE_FRAMES > 0
    jsl f:beside_drop           ; the cells beside a frame that name its tiles
    bcc not_carried
    jsl f:beside_put
not_carried:
.endif
    jsl pano_load
    jsl pano_fill
    bra uploaded
live:
    jsl pano_live
uploaded:
    ; `pano_load` went through `LZ2_BUFFER`, which on the map holds the
    ; battle animation's last frame and the bytecode carried from another
    ; map —which may be the page running this `ChangePBG`: `code_ptr`
    ; points into it, and it comes back byte for byte from its stream—.
    ; Both are rebuilt as `back_to_map` does. The ChipSet animation's
    ; drawings are above what a panorama takes: see `LZ2_CAP_PANORAMA`.
    jsl f:anim_buf_clear
    jsl f:code_carry_after + FAST
    lda #1
    sta tint_pending            ; its colours, tinted: see `pano_palette`
same:
    rtl
.endproc

; The tiles of the record at `PANO_ENT`, from their LZ2 stream into
; `LZ2_BUFFER`'s bank at Y: RAM only, so it may run with the screen on.
; From `pano_load` and `pano_live`, with the data bank at 0. I16; keeps
; the width of A.
.proc pano_unpack
.a8
.i16
    php
    rep #$20
.a16
    lda f:PANO_ENT
    tax
    lda f:pano_table + PT_TILES, x
    pha
    sep #$20
.a8
    lda #^LZ2_BUFFER
    sta f:LZ2_BANK
    lda f:pano_table + PT_TILES + 2, x
    plx
    jsl f:lz2_decompress + FAST
    plp
    rtl
.endproc

; A `ChangePBG` to another picture **with the screen on**: what `pano_load`
; and `pano_fill` do in forced blank, with the screen showing the frame it
; showed. Until 2026-11-17 it went up in forced blank wherever it fell, on
; the belief that the maps that swap do it behind the fade of entering
; them; but RM2k runs an autostart page only once the fade-in is over
; —`Scene_Map::FinishPendingTeleport3` in EasyRPG—, and Zounds' map 31,
; whose autostart picks the panorama by the time of day, went black for
; ten frames after its fade-in: see
; `tasks/zounds-a-black-flash-after-the-fade-in.md` in the tasks
; repository. RM2k swaps it from one frame to the next.
;
; The console cannot: the new picture goes in the same VRAM tiles as the
; one shown —there is no room for both, see "A `ChangePBG` to another
; picture" in the book's VRAM page— and a picture's tiles and ring are up
; to 28 KB, where a vblank takes about 6. So the work that is RAM only
; —the LZ2 of the tiles, the ring's 32 rows— is done with the screen on,
; and the DMAs go a piece at a time in the vblanks, with the panorama's
; layer off the main screen meanwhile: what shows through it is the
; backdrop. Measured on map 31: four vblanks with the layer off, and the
; main loop held some thirteen frames, as long as the black was, with the
; screen showing the frame before —the characters stand still—. The
; message window is BG2 in mode 3 too, so a box open on those frames goes
; off with it. A8, I16.
LIVE_PIECE = 512                ; bytes a DMA: three lines
LIVE_RING  = $1000              ; the ring's two screens of 32x32
; Tiles up to this many leave room for the ring before them in the buffer.
LIVE_BOTH  = ANIM_DRAWINGS - LZ2_BUFFER - LIVE_RING + 1
.proc pano_live
.a8
.i16
    php
    phb
    pea $0000
    plb
    plb
    rep #$30
.a16
    lda f:PANO_ENT
    tax
    lda f:pano_table + PT_BYTES1, x
    clc
    adc f:pano_table + PT_BYTES2, x
    cmp #LIVE_BOTH
    bcs apart
    ; Both fit in the buffer, the ring first and the tiles after it: all of
    ; the CPU's work with the layer still on, and off only for the DMAs.
    jsr live_ring
    ldy #.loword(LZ2_BUFFER) + LIVE_RING
    jsl pano_unpack
    jsr live_off
    ldx #.loword(LZ2_BUFFER) + LIVE_RING
    jsr live_tiles
    jsr live_ring_up
    bra on
apart:
    ; A picture of more than `LIVE_BOTH` bytes: the ring goes where its
    ; tiles were, once they are up.
    ldy #.loword(LZ2_BUFFER)
    jsl pano_unpack
    jsr live_off
    ldx #.loword(LZ2_BUFFER)
    jsr live_tiles
    jsr live_ring
    jsr live_ring_up
on:
.if ::MESSAGE_FRAMES > 0
    sep #$20
.a8
    jsl f:beside_drop           ; the cells beside a frame that name its tiles
    bcc not_carried
    jsr live_wait
    jsl f:beside_put
not_carried:
.endif
.ifdef layer_text_on
    sep #$20
.a8
    lda f:LAYER_USED            ; and the ones on the lines of a window
    beq no_lines                ; without its background: message_layer.s
    jsr live_wait
    jsl f:msg_layer_drop
no_lines:
.endif
    ; Its colours, the backdrop in mode 1, and the layer back on, in the
    ; same vblank.
    sep #$20
.a8
    jsr live_wait
    rep #$20
.a16
    lda f:PANO_ENT
    tax
    lda f:pano_table + PT_BACKDROP, x
    cmp #$FFFF
    beq no_backdrop
    sep #$20
.a8
    stz CGADD
    sta CGDATA
    xba
    sta CGDATA
no_backdrop:
    sep #$20
.a8
    jsl pano_colors
    lda f:PANO_ON
    cmp #1
    bne mode3_on
    lda #$17
    bra layer_on
mode3_on:
    lda #$13
layer_on:
    sta TM
    plb
    plp
    rtl
.endproc

; The ring, into `LZ2_BUFFER`'s first `LIVE_RING` bytes: `pano_fill` with
; `PANO_LIVE` set. A16, I16 and the data bank at 0, and so it returns.
.proc live_ring
.a16
.i16
    lda #1
    sta f:PANO_LIVE
    sep #$20
.a8
    jsl pano_fill
    rep #$30
.a16
    lda #0
    sta f:PANO_LIVE
    rts
.endproc

; The ring up from `LZ2_BUFFER`, to its two screens. A16, I16.
.proc live_ring_up
.a16
.i16
    lda f:PANO_ENT
    tax
    lda f:pano_table + PT_VRAM_MAP, x
    ldx #.loword(LZ2_BUFFER)
    ldy #LIVE_RING
    jsr live_dma
    rep #$30
.a16
    rts
.endproc

; The panorama's layer off the main screen, in a vblank, before what it
; shows starts to change. A16, I16, and so it returns.
.proc live_off
.a16
.i16
    sep #$20
.a8
    jsr live_wait
    lda f:PANO_ON
    cmp #1
    bne mode3
    lda #$13                    ; mode 1: BG1, BG2 and the sprites, no BG3
    bra off
mode3:
    lda #$11                    ; mode 3: BG1 and the sprites, no BG2
off:
    sta TM
    rep #$30
    rts
.endproc

; The tiles up from `LZ2_BUFFER` at X, in their one or two stretches.
; A16, I16, and so it returns.
.proc live_tiles
.a16
.i16
    txy                         ; the source, meanwhile
    lda f:PANO_ENT
    tax
    lda f:pano_table + PT_BYTES2, x
    pha
    lda f:pano_table + PT_VRAM2, x
    pha
    lda f:pano_table + PT_BYTES1, x
    pha
    lda f:pano_table + PT_VRAM1, x
    tyx
    ply                         ; the first stretch's bytes
    jsr live_dma                ; X past what it took
    rep #$30
    pla                         ; the second stretch's VRAM word
    ply                         ; and its bytes
    cpy #0                      ; none: a DMA of zero bytes would take 64 KB
    beq none
    jsr live_dma
    rep #$30
none:
    rts
.endproc

; Y bytes from `LZ2_BUFFER` + X to VRAM word A, `LIVE_PIECE` at a time, each
; one started only where `live_wait` says it ends inside the vblank. A16,
; I16 and the data bank at 0; returns A8, with X past what it took.
.proc live_dma
.a16
.i16
    sta VMADDL
    stx A1T0L
    sep #$20
.a8
    lda #$80
    sta VMAIN
    lda #^LZ2_BUFFER
    sta A1B0
    lda #$01
    sta DMAP0                   ; two registers, word by word
    lda #$18
    sta BBAD0
piece:
    jsr live_wait
    rep #$20
.a16
    cpy #LIVE_PIECE
    bcc last
    lda #LIVE_PIECE
    bra go
last:
    tya
go:
    sta DAS0L
    pha
    sep #$20
.a8
    lda #$01
    sta MDMAEN
    rep #$20
.a16
    tya
    sec
    sbc 1, s
    tay
    pla
    sep #$20
.a8
    cpy #0
    bne piece
    rep #$20
.a16
    lda A1T0L                   ; where the channel stopped
    tax
    sep #$20
.a8
    rts
.endproc

; Returns inside a vblank, before line 256: a `LIVE_PIECE` started there
; ends before the vblank does, at line 261 on NTSC. The lines go up to 311
; on PAL, where this just leaves some unused. A8, data bank 0; keeps X and
; Y.
.proc live_wait
.a8
.i16
again:
    lda HVBJOY
    bpl outside                 ; not in the vblank: wait for the next
    lda STAT78                  ; resets the counters' flip-flop
    lda SLHV
    lda OPVCT
    lda OPVCT                   ; bit 8 of the line
    and #$01
    bne late
    rts
late:
    lda HVBJOY
    bmi late                    ; this one is too far gone
outside:
    lda HVBJOY
    bpl outside
    bra again
.endproc

; One row `pano_row` built, from `PANO_STRIP_ROW` into `LZ2_BUFFER` where
; its VRAM goes, counted from the ring's first word: its first screen's
; half there and its second's $800 bytes further, as `pano_row_dma` would
; upload them. From `pano_fill`, A16 and I16 and the data bank at $7E;
; clobbers A, X and Y, and keeps the bank.
.proc pano_row_keep
.a16
.i16
    phb
    lda f:PANO_ENT
    tax
    lda f:PANO_ROWV
    sec
    sbc f:pano_table + PT_VRAM_MAP, x
    asl a                       ; words to bytes
    pha
    clc
    adc #.loword(LZ2_BUFFER)
    tay
    ldx #.loword(PANO_STRIP_ROW)
    lda #63
    mvn #^PANO_STRIP_ROW, #^LZ2_BUFFER
    pla
    clc
    adc #.loword(LZ2_BUFFER) + $800
    tay
    ldx #.loword(PANO_STRIP_ROW) + 64
    lda #63
    mvn #^PANO_STRIP_ROW, #^LZ2_BUFFER
    plb
    rtl
.endproc

; Picture A of the map whose first record is `PANO_BASE`: into `PANO_IMG`,
; and its record into `PANO_ENT`; one the map does not have —a saved game's
; from another map or another build— is its first. A8, I16; keeps X and Y.
.proc pano_at
.a8
.i16
    php
    phx
    pha
    rep #$20
.a16
    lda f:PANO_BASE
    tax
    sep #$20
.a8
    pla
    cmp f:pano_table + PT_IMAGES, x
    bcc has_it
    lda #0
has_it:
    sta f:PANO_IMG
    rep #$20
.a16
    and #$00FF
    asl a
    asl a
    asl a
    asl a
    asl a
    asl a                       ; PANO_STRIDE
    clc
    adc f:PANO_BASE
    sta f:PANO_ENT
    plx
    plp
    rtl
.endproc
.assert PANO_STRIDE = 64, error, "pano_at multiplies by PANO_STRIDE with six shifts"

; The colours of the picture shown, in a map that swaps pictures, over the
; ones its map record uploaded, which are its first picture's: from
; `pano_load`, with the screen off and the data bank at 0. A8, I16.
.proc pano_colors
.a8
.i16
    php
    rep #$30
.a16
    lda f:PANO_ENT
    tax
    lda f:pano_table + PT_PAL_N, x
    beq none                    ; a DMA of zero bytes would be 64 KB
    asl a
    sta DAS0L
    lda f:pano_table + PT_PAL, x
    sta A1T0L
    sep #$20
.a8
    lda f:pano_table + PT_PAL + 2, x
    sta A1B0
    lda f:pano_table + PT_PAL_AT, x
    sta CGADD
    lda #$00
    sta DMAP0                   ; one register, byte by byte
    lda #$22
    sta BBAD0                   ; CGDATA
    lda #$01
    sta MDMAEN
none:
    plp
    rtl
.endproc

; In a map that swaps pictures the colours of the one it shows go over the
; ones its map record carries, which are its first picture's, and RM2k
; tints them with the map: the tint takes them as one more palette. With
; `tint_ptr`, `tint_count` and `tint_cgadd` at them, A is 1; in any other
; map, 0, and nothing is touched. From `apply_tint`, after the map's.
.proc pano_palette
.a8
.i16
    lda f:PANO_ON
    beq none
    php
    rep #$30
.a16
    lda f:PANO_ENT
    tax
    lda f:pano_table + PT_PAL_N, x
    beq keeps
    sta tint_count
    lda f:pano_table + PT_PAL, x
    sta tint_ptr
    plp
.a8
    lda f:pano_table + PT_PAL + 2, x
    sta tint_ptr + 2
    lda f:pano_table + PT_PAL_AT, x
    sta tint_cgadd
    lda #1
    rtl
keeps:
    plp
none:
    lda #0
    rtl
.endproc

; In mode 1 the screen's backdrop is part of the panorama —the colour it draws
; most, see `background::panorama` in Wally—, and RM2k tints the panorama: the
; tint takes it as one more palette, of one colour at entry 0. With
; `tint_ptr` and `tint_count` at it, A is 1; in any other map, 0, and nothing
; is touched. From `apply_tint`, `upload_palettes` and `flash_backdrop`.
.proc pano_backdrop
.a8
.i16
    lda f:PANO_ON
    cmp #1
    bne none
    php
    rep #$30
.a16
    lda f:PANO_ENT
    tax
    lda f:pano_table + PT_BACKDROP, x
    cmp #$FFFF
    beq keeps
    txa
    clc
    adc #.loword(pano_table + PT_BACKDROP)
    sta tint_ptr
    lda #1
    sta tint_count
    plp
.a8
    lda #^pano_table
    sta tint_ptr + 2
    lda #1
    rtl
keeps:
    plp
none:
    lda #0
    rtl
.endproc


.popseg
