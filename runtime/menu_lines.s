.segment "FAR"
; **The whole file's code is in `FAR4`**, and `FAR` above is only what the
; next file in main.s inherits: every door in is a `jsl`.
.pushseg
.segment "FAR4"
.a8
.i16

; --- the pause menu's lines, evenly spaced -------------------------------------
;
; A member's row has five lines: the name, the level, the HP and the SP, two
; cells each on BG2, and the experience in sprites. In the tilemap the four
; go every 16 lines, with the tiles and the texts of the slot screen and the
; actor choice; five at 16 do not fit in the row, so on screen each one is
; raised over the one before it, `MENU_LINE_STEP` from it.
;
; **BG2 also has the faces, the commands and the gold, which must not
; move**, so BG2VOFS cannot be what raises them. The menu is in mode 2, where
; BG3 is no layer: the PPU reads from its tilemap each column's own scroll
; —"offset per tile"—, and only the columns of the text have one. Which row
; it reads is BG3VOFS, whatever line it draws, so an HDMA that writes it
; at the start of each line of text changes what they are raised:
; `menu_line_hdma`. The rows themselves, `menu_line_offsets`, are at the end
; of BG2's own tilemap, under the screen. The converter makes both: see
; `menu_lines` in rm2k-snes-mapdata.
;
; **Mode 2 has both layers at 4bpp**, so the menu's bars, on BG1, do not
; share the 8bpp tiles of the actor choice and the slot cursor, which are in
; mode 3: they have theirs, in BG2's palette `MENU_BARS_PALETTE`. Every
; screen the menu opens puts mode 3 back with `pano_mode3` and turns the
; HDMA off, and the menu comes back through `menu_upload`.
;
; Until 2026-12-22 the experience went 11 lines under the SP, and the others
; 16 apart.

MENU_LINES_HDMA = $80           ; channel 7
.assert MENU_LINE_OFFSETS_VRAM + (MENU_CELL_LINES - 1) * 32 <= SLOT_MAP + $400, error, "the menu's column offsets go past its tilemap"

; The bars' tiles and colours, an empty BG1 and the columns' offsets, from
; `menu_upload`: with the screen off, after the tilemap is blank. With the
; data bank at 0.
.proc menu_bars_upload
.a8
.i16
    lda #$80
    sta VMAIN
    lda #$01
    sta DMAP0
    lda #$18
    sta BBAD0
    rep #$20
.a16
    lda #TARGET_VRAM
    sta VMADDL
    lda #(MENU_BARS_TILES * 32)
    sta DAS0L
    lda #.loword(menu_bars_tiles)
    sta A1T0L
    sep #$20
.a8
    lda #^menu_bars_tiles
    sta A1B0
    lda #$01
    sta MDMAEN
    rep #$20
.a16
    lda #MENU_LINE_OFFSETS_VRAM
    sta VMADDL
    lda #((MENU_CELL_LINES - 1) * 32 * 2)
    sta DAS0L
    lda #.loword(menu_line_offsets)
    sta A1T0L
    sep #$20
.a8
    lda #^menu_line_offsets
    sta A1B0
    lda #$01
    sta MDMAEN
    lda #MENU_BARS_CGRAM
    sta CGADD
    rep #$20
.a16
    lda #(MENU_BARS_COLORS * 2)
    sta DAS0L
    lda #.loword(menu_bars_cgram)
    sta A1T0L
    sep #$20
.a8
    lda #^menu_bars_cgram
    sta A1B0
    stz DMAP0
    lda #$22
    sta BBAD0
    lda #$01
    sta MDMAEN
    jml f:bg1_blank             ; its `rtl` is this one's
.endproc

; Mode 2, and the HDMA: from `menu_exp_paint`, in the vblank where the
; screen comes on. With the data bank at 0.
.proc menu_lines_on
.a8
.i16
    lda #$02
    sta BGMODE
    sta DMAP7                   ; one register, written twice
    lda #(SLOT_MAP / 1024 * 4)
    sta BG3SC
    stz BG3HOFS
    stz BG3HOFS
    lda #<BG3VOFS
    sta BBAD7
    ldx #.loword(menu_line_hdma)
    stx A1T7L
    lda #^menu_line_hdma
    sta A1B7
    lda #MENU_LINES_HDMA
    sta HDMAEN
    rtl
.endproc
.popseg
