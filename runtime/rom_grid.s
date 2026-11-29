; --- the grids that stay in the cartridge ------------------------------------
;
; A map's grid lives in WRAM, the upper halves of $7E and $7F —see `GRID` in
; far_ram.s—, which is 64 KB. A grid that fits there neither one byte a cell
; nor two —Vampires Dawn's world, 300x300 with more than 256 blocks, is
; 180,000 bytes— stays in the cartridge, raw, and is read where it is: see
; `Map::grid_in_rom` in rm2k-snes-mapdata, which decides it, and the task
; `vampires-dawn-s-world-grid-does-not-fit-in-wram.md`, which measured it.
;
; **The grid is never written**: a `TileSubstitution` is a pair `cell_replaced`
; applies after reading, so what a map changes is already apart from its
; grid. The one writer, `posed_grid`, the converter refuses on such a map.
; And every read already goes through `cells_ptr`, a 24-bit pointer, so the
; reads do not change. What does is what **builds or moves** that pointer:
;
; * **The shape.** In WRAM the grid is two upper halves, and crossing from
;   one to the other skips the lower half: `ptr_more`, `ptr_minus` and
;   `ptr_more_far`. In the cartridge it is one block of more than a bank,
;   which the packing starts at a whole bank and goes on into the next ones
;   —`$C5:FFFF` is followed by `$C6:0000`—, so crossing only carries into
;   the bank. Those three test `grid_linear` only where they cross, which
;   on a WRAM grid is the path a row takes once in 32 KB.
; * **Where it starts**: `window_start`, from `grid_base`.
; * **A cell's address**: `cell_ptr` and `wrap_ptr` compute a sixteen-bit
;   offset and take its bit 15 as the bank, which fits 64 KB. On such a map
;   they come to `grid_ptr`, which computes it in 24 bits.
;
; What lives behind the grid —the block table and its passability, the
; bytecode, the page table— still goes to WRAM, where `lz2_grid` puts it:
; the grid's two streams are empty, so it starts at `GRID_HIGH`.
;
; **Only a cartridge with such a map assembles any of this**: without
; `rom_grids` in the `.inc` this file is empty, and so are the tests in the
; routines above. Every other cartridge comes out as it did.

.ifdef rom_grids

.pushseg
.segment "BSS"
; $FFFF while the map being played has its grid in the cartridge, 0 if in
; WRAM: a word, so that `bit` sees it in N with either width. And where its
; grid starts: `GRID`, or the cartridge's block. `grid_find` sets both.
grid_linear: .res 2
grid_base:   .res 3
.popseg

.pushseg
.segment "FARBSS"
GRID_X: .res 2                  ; `grid_ptr`'s cell, in 16x16 cells
GRID_Y: .res 2
.popseg

.pushseg
.segment "FAR4"
.a16
.i16

; From `enter_map`, with the record's grid byte in A —bit 1, the grid stays
; in the cartridge— and the record's offset in X: sets `grid_linear` and
; `grid_base` for this map. Keeps A and X. A16, I16.
.proc grid_find
.a16
.i16
    pha
    phx
    and #$0002
    beq in_wram
    ldx #0
seek:
    lda f:rom_grid_table, x
    cmp #$FFFF
    beq in_wram                 ; not there: cannot happen, the converter lists them all
    cmp map_current
    beq found
    txa
    clc
    adc #5
    tax
    bra seek
found:
    lda f:rom_grid_table + 2, x
    sta f:grid_base
    sep #$20
.a8
    lda f:rom_grid_table + 4, x
    sta f:grid_base + 2
    rep #$20
.a16
    lda #$FFFF
    bra set
in_wram:
    lda #.loword(GRID)
    sta f:grid_base
    sep #$20
.a8
    lda #^GRID
    sta f:grid_base + 2
    rep #$20
.a16
    lda #0
set:
    sta f:grid_linear
    plx
    pla
    rtl
.endproc

; `cells_ptr` at cell (`GRID_X`, `GRID_Y`) of a grid in the cartridge:
; `grid_base + GRID_Y * strip_step_col + GRID_X * cell_bytes`, in 24 bits.
; The row's product is the CPU's eight by eight multiplier four times —the
; low bytes, the two cross products a byte up, and the high bytes two up,
; which only reach the bank byte—, as `cell_ptr` does with three. Keeps X
; and Y; any widths in, the same out.
.proc grid_ptr
    php
    sep #$20
.a8
    lda f:GRID_Y
    sta WRMPYA
    lda strip_step_col
    sta WRMPYB                  ; y low times stride low: what follows pays for it
    rep #$20
.a16
    lda f:GRID_X
    bit cell_mask               ; N, its bit 15: set only in a wide grid
    bpl narrow
    asl a
narrow:
    clc
    adc f:grid_base
    sta cells_ptr
    sep #$20
.a8
    lda f:grid_base + 2
    adc #0
    sta cells_ptr + 2
    rep #$20
.a16
    lda RDMPYL
    clc
    adc cells_ptr
    sta cells_ptr
    sep #$20
.a8
    lda cells_ptr + 2
    adc #0
    sta cells_ptr + 2
    lda strip_step_col + 1
    sta WRMPYB                  ; y low times stride high: WRMPYA is still y low
    nop
    nop
    nop
    nop
    rep #$20
.a16
    lda RDMPYL
    clc
    adc cells_ptr + 1           ; a byte up: the middle and the bank bytes
    sta cells_ptr + 1
    sep #$20
.a8
    lda f:GRID_Y + 1
    sta WRMPYA
    lda strip_step_col
    sta WRMPYB                  ; y high times stride low
    nop
    nop
    nop
    nop
    rep #$20
.a16
    lda RDMPYL
    clc
    adc cells_ptr + 1
    sta cells_ptr + 1
    sep #$20
.a8
    lda strip_step_col + 1
    sta WRMPYB                  ; y high times stride high: WRMPYA is still y high
    nop
    nop
    nop
    nop
    lda RDMPYL                  ; two bytes up: only its low byte lands
    clc
    adc cells_ptr + 2
    sta cells_ptr + 2
    plp
    rtl
.endproc

.popseg
.endif
