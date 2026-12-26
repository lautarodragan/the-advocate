.segment "CODE"

; --- the map's moving window ----------------------------------------------------
; The PPU's tilemap is 64x32 cells and the game's maps go up to 1000x80: the
; whole map is never in VRAM. What there is is a window treated as a torus
; —cell (mx,my) always lives in slot (mx mod 64, my mod 32)— and kept up by
; rewriting the column or the row that just came on screen. The one leaving is
; 32 columns or 4 rows outside, so nobody sees it while it is overwritten.
;
; The hardware scroll wraps by itself: the register is 10 bits, that is, 1024
; pixels, and 1024 is a multiple of the 512 the window measures across. The
; camera position is written to it as is and lands where it should.
;
; What comes out of the ROM is not a tilemap but a grid of blocks: RM2k's 16x16
; cell, which is the unit the game was drawn with and which repeats a great
; deal. The block carries its four background cells, its four upper-layer cells
; and its passability, all together. Storing it like that is what takes the
; largest map from 175 KB —more than the whole ROM— down to 40.

; The grid reaches 40 KB and does not fit in a bank, so it is walked with a
; 24-bit pointer. It lives in the upper half of the two WRAM banks —see
; `GRID`—, which has the same shape as a LoROM bank: going past $FFFF does
; not lead to the next bank's $0000 but to its $8000, and these two routines
; are the only ones that know that. It was like this when the grid was read
; from the cartridge, and that is why moving it to WRAM touched nobody else.
;
; A grid too big for WRAM is in the cartridge again, but in whole banks that
; follow each other, where crossing does not skip a half: the two test
; `grid_linear` only where they cross. See rom_grid.s.
.proc ptr_more
.a16
.i16
    clc
    adc cells_ptr
    sta cells_ptr
    bcc ready
.ifdef rom_grids
    bit grid_linear             ; N: whole banks, nothing to skip
    bmi next_bank
.endif
    clc
    adc #$8000
    sta cells_ptr
next_bank:
    sep #$20
.a8
    lda cells_ptr + 2
    inc a
    sta cells_ptr + 2
    rep #$20
.a16
ready:
    rts
.endproc

.proc ptr_minus
.a16
.i16
    eor #$FFFF                  ; subtracting is adding the complement
    sec
    adc cells_ptr
.ifdef rom_grids
    bcc borrows                 ; only a grid of whole banks borrows: it is at $8000 or more in WRAM
.endif
    cmp #$8000
    bcs saves                   ; still inside the bank's upper half
.ifdef rom_grids
    bit grid_linear             ; N: whole banks, where a low half is the grid too
    bmi saves
.endif
    clc
    adc #$8000
    sta cells_ptr
    sep #$20
.a8
    lda cells_ptr + 2
    dec a
    sta cells_ptr + 2
    rep #$20
.a16
    rts
saves:
    sta cells_ptr
    rts
.ifdef rom_grids
borrows:
    sta cells_ptr
    sep #$20
.a8
    lda cells_ptr + 2
    dec a
    sta cells_ptr + 2
    rep #$20
.a16
    rts
.endif
.endproc

.proc ptr_from_cells
.a16
.i16
    lda cells
    sta cells_ptr
    sep #$20
.a8
    lda cells + 2
    sta cells_ptr + 2
    rep #$20
.a16
    rts
.endproc

.pushseg
.segment "BSS"
; How many bytes a grid cell takes: 2, or 1 in a narrow grid. `enter_map`
; sets it and `cell_mask` from the record —`M_GRID_NARROW`—; see `GRID`.
cell_bytes: .res 2
.popseg

; A, a count of grid cells, in bytes: doubled unless the grid is narrow.
; See `cell_bytes`. It touches neither X nor Y.
.proc cells_to_bytes
.a16
.i16
    bit cell_mask               ; N, its bit 15: set only in a wide grid
    bpl narrow
    asl a
narrow:
    rts
.endproc

.proc ptr_to_cells
.a16
.i16
    lda cells_ptr
    sta cells
    sep #$20
.a8
    lda cells_ptr + 2
    sta cells + 2
    rep #$20
.a16
    rts
.endproc

; A = the block the grid says; returns with the one to use, which is different
; only if some `TileSubstitution` changed it. **Everyone** who reads a cell
; goes through here: the two strips and the passability, which in this port
; travels inside the block. Passability following the substitution is what
; RM2k does: `IsPassableLowerTile` looks at `map_info.lower_tiles` before
; `passages_down`.
;
; It uses Y, which is free in all three callers: the two that build strips load
; it right after with the block's offset, and `pass_of_ptr` too. X comes back
; as it was, and there it does matter: it is the strip's slot. The table is
; outside bank 0 and the 65816 only reaches it with X, so X is saved while
; there is something to look up.
;
; With no substitutions set —the 328 maps of today's game— it is four cycles
; and a branch, which is what it cost to put it on the hot path.
.proc cell_replaced
.a16
.i16
    ldy sub_n
    beq ready
    phx
    tyx
seek:
    dex
    dex
    cmp f:sub_key, x
    beq found
    cpx #$0000
    bne seek
    plx
    rts
found:
    lda f:sub_value, x
    plx
ready:
    rts
.endproc

; Builds column X of the map —in 8x8 cells— and leaves in col_addr where it
; goes.
;
; All 32 rows of the window are filled, not the 29 that are visible. Each row's
; slot is fixed, row mod 32, so writing extra cannot overwrite anything being
; looked at, and it saves keeping track of which part of the column was
; already right.
.proc build_column
.a16
.i16
.ifdef wrap_maps
    jsl f:wrap_build_column     ; a map that loops builds it there, and returns
.endif                          ; from here: see wrap.s
    stz col_addr
    cpx map_cw
    bcc inside
    rts                         ; past the edge: nothing to draw
inside:
.ifdef paint_table
    txa
    sta f:PAINT_ARG             ; for `paint_column`, below
.endif

    ; Where it lands in VRAM. The window is two 32x32 screens side by side, and
    ; the right one lives 1024 words further on, not next to it.
    txa
    and #(WINDOW_COLS - 1)
    sta temp
    and #$001F
    clc
    adc f:FAR_VRAM_MAP          ; the layout picks it: see LAYOUT_WINDOW_BOTH
    sta col_addr
    lda temp
    and #$0020
    beq left
    lda col_addr
    clc
    adc #1024
    sta col_addr
left:

    ; The block is 16x16: the block column is half the cell column and the
    ; leftover bit says which of its two halves it is.
    txa
    and #$0001
    asl a                       ; 0 the left half, 2 the right
    sta strip_ofs
    txa
    lsr a                       ; the block column
    jsr cells_to_bytes
    sta temp

    jsr ptr_from_cells
    lda temp
    jsr ptr_more

    ; The window's top row decides the slot where it starts and which half of
    ; the block it lands in.
    lda win_row
    and #$0001
    beq from_up
    lda strip_ofs
    ora #$0004                  ; starts at the block's bottom half
    sta strip_ofs
from_up:
    lda win_row
    and #(WINDOW_ROWS - 1)
    asl a
    tax                         ; the slot, in bytes

    ; How many rows lie ahead: the whole window, or whatever is left of the
    ; map.
    lda map_ch
    sec
    sbc win_row
    cmp #WINDOW_ROWS
    bcc short
    lda #WINDOW_ROWS
short:
    sta strip_left

    ; The block index goes in Y and the slot in X, and not the other way
    ; around: the block table no longer lives in bank 0 —with several maps it
    ; does not fit— so it is read with a 24-bit pointer, and that mode only
    ; indexes by Y.
.ifdef shade_maps
    jsr shade_mark              ; where the walk starts, for BG3's: shade.s
.endif
row:
    lda [cells_ptr]             ; this cell's block
    and cell_mask
    jsr cell_replaced
    asl a
    asl a
    asl a
    asl a                       ; its record is 16 bytes
    clc
    adc strip_ofs
    tay
    lda [blocks_ptr], y
    sta strip_col, x            ; the background cell
    lda [blocks8_ptr], y
    sta strip_col2, x           ; and the upper layer's

    inx
    inx
    txa
    and #(WINDOW_ROWS * 2 - 1)  ; the window wraps
    tax

    lda strip_ofs
    eor #$0004                  ; the other half of the block
    sta strip_ofs
    and #$0004
    bne same                    ; still in the same block
    lda strip_step_col
    jsr ptr_more                ; to the next block row
same:
    dec strip_left
    bne row
.ifdef shade_maps
    jsr shade_column            ; and BG3's, on a map with shades
.endif
.ifdef paint_table
    ; A painted map's BG1 is the painting, not the blocks: see painted.s.
    jsl f:paint_column
.endif
    rts
.endproc

; The mirror image of the previous one: builds row X of the map in strip_row.
; All that changes is which of the two axes alternates inside the block and
; how far the pointer advances when going from one to the next.
.proc build_row
.a16
.i16
.ifdef wrap_maps
    jsl f:wrap_build_row        ; a map that loops builds it there, and returns
.endif                          ; from here: see wrap.s
    stz row_addr
    cpx map_ch
    bcc inside
    rts                         ; past the bottom edge
inside:
.ifdef paint_table
    txa
    sta f:PAINT_ARG             ; for `paint_row`, below
.endif
    txa
    and #(WINDOW_ROWS - 1)
    asl a
    asl a
    asl a
    asl a
    asl a                       ; each screen row is 32 words
    clc
    adc f:FAR_VRAM_MAP
    sta row_addr

    txa
    and #$0001
    asl a
    asl a                       ; 0 the block's top half, 4 the bottom
    sta strip_ofs
    txa
    lsr a
    sta temp                    ; the block row coming in

    ; The anchor points at the window's top block row; the one coming in may be
    ; up to fourteen rows further down, if it is the one at the foot of the
    ; screen.
    jsr ptr_from_cells
    lda temp
    sec
    sbc win_block
    beq in_row
    tax
low:
    lda strip_step_col
    jsr ptr_more
    dex
    bne low
in_row:
    ; The row starts MARGIN_COLS columns before the window, which is the same
    ; range `fill_window` and `stream_map` load: [win_col - MARGIN_COLS,
    ; win_col + 60). If it started at win_col, the row's last four columns
    ; —win_col + 60 to 63— would overwrite, on the torus, the slots of the left
    ; margin, and that was seen: the corner of the screen on map 2 showed
    ; columns from 64 further on. Negative columns and the ones past the right
    ; edge go empty, as in `build_column`.
    lda win_col
    sec
    sbc #MARGIN_COLS
    sta row_col
    and #(WINDOW_COLS - 1)
    asl a
    tax                         ; the first column's slot, in bytes
    lda #WINDOW_COLS
    sta strip_total
empty_left:
    lda row_col
    bpl with_map
    stz strip_row, x
    stz strip_row2, x
    inx
    inx
    txa
    and #(WINDOW_COLS * 2 - 1)
    tax
    inc row_col
    dec strip_total
    bra empty_left
with_map:
    lda row_col
    and #$0001
    beq from_left
    lda strip_ofs
    ora #$0002
    sta strip_ofs
from_left:
    lda row_col
    lsr a                       ; the leftmost block column
    jsr cells_to_bytes
    jsr ptr_more
    lda map_cw
    sec
    sbc row_col
    cmp strip_total
    bcc short
    lda strip_total
short:
    sta strip_left
.ifdef shade_maps
    jsr shade_mark              ; where the walk starts, for BG3's: shade.s
.endif
    lda strip_left
    beq empty_right             ; the whole row falls outside the map
column:
    lda [cells_ptr]
    and cell_mask
    jsr cell_replaced
    asl a
    asl a
    asl a
    asl a
    clc
    adc strip_ofs
    tay
    lda [blocks_ptr], y
    sta strip_row, x
    lda [blocks8_ptr], y
    sta strip_row2, x

    inx
    inx
    txa
    and #(WINDOW_COLS * 2 - 1)
    tax

    lda strip_ofs
    eor #$0002                  ; the other half of the block, now across
    sta strip_ofs
    and #$0002
    bne same
    lda cell_bytes
    jsr ptr_more                ; to the next block over
same:
    dec strip_total
    dec strip_left
    bne column
empty_right:
    lda strip_total
    beq ready
    stz strip_row, x
    stz strip_row2, x
    inx
    inx
    txa
    and #(WINDOW_COLS * 2 - 1)
    tax
    dec strip_total
    bra empty_right
ready:
.ifdef shade_maps
    jsr shade_row               ; and BG3's, on a map with shades
.endif
.ifdef paint_table
    ; A painted map's BG1 is the painting, not the blocks: see painted.s.
    jsl f:paint_row
.endif
    rts
.endproc

.ifdef shade_maps
; --- BG3's strips, on a map with shades ----------------------------------------
;
; `build_column` and `build_row` mark where their walk over the grid starts,
; and once they built the ground's and the layer above's they walk it again
; for BG3's cells, which each block carries in WRAM behind its
; passability, `SHADE_BEHIND` bytes past the block table: see shade.s. Again
; and not in their loop, so that a map without shades —and every cartridge
; without one, which assembles none of this— pays a flag a strip and not
; a read a cell. Here, in bank 0, because the walk is theirs: `ptr_more`
; and `cell_replaced`.

; The walk's start: `cells_ptr`, `strip_ofs`, the slot in X and the cells
; inside the map. A16; keeps X.
.proc shade_mark
.a16
.i16
    lda f:SHADE_ON
    beq off
    lda cells_ptr
    sta f:SHADE_P
    lda cells_ptr + 1           ; the bank, in the high byte
    sta f:SHADE_P + 1
    lda strip_ofs
    sta f:SHADE_OFS
    txa
    sta f:SHADE_SLOT
    lda strip_left
    sta f:SHADE_LEFT
off:
    rts
.endproc

; And back to it, for the walk: X the slot. A16.
.proc shade_restore
.a16
.i16
    lda f:SHADE_P + 1
    sta cells_ptr + 1
    lda f:SHADE_P
    sta cells_ptr
    lda f:SHADE_OFS
    sta strip_ofs
    lda f:SHADE_LEFT
    sta strip_left
    lda f:SHADE_SLOT
    tax
    rts
.endproc

; A, a block: its BG3 cell at `strip_ofs`, into A. Y is spent.
.proc shade_word
.a16
.i16
    asl a
    asl a
    asl a                       ; eight bytes a block
    clc
    adc strip_ofs               ; 0 top-left, 2 top-right, 4 and 6 below
    clc
    adc f:SHADE_BEHIND
    tay
    lda [blocks_ptr], y
    rts
.endproc

; The column `build_column` built, into `SHADE_COL`, and the blank cell in
; the window's rows past the map's foot.
.proc shade_column
.a16
.i16
    lda f:SHADE_ON
    bne on
    rts
on:
    jsr shade_restore
    lda strip_left
    beq rest
cell:
    lda [cells_ptr]
    and cell_mask
    jsr cell_replaced
    jsr shade_word
    sta f:SHADE_COL, x
    inx
    inx
    txa
    and #(WINDOW_ROWS * 2 - 1)
    tax
    lda strip_ofs
    eor #$0004                  ; the other half of the block
    sta strip_ofs
    and #$0004
    bne same
    lda strip_step_col
    jsr ptr_more                ; to the next block row
same:
    dec strip_left
    bne cell
rest:
    lda #WINDOW_ROWS
    sec
    sbc f:SHADE_LEFT
    beq done
    sta strip_left
blank:
    lda f:SHADE_BLANK
    sta f:SHADE_COL, x
    inx
    inx
    txa
    and #(WINDOW_ROWS * 2 - 1)
    tax
    dec strip_left
    bne blank
done:
    rts
.endproc

; The row `build_row` built, into `SHADE_ROW`, and the blank cell in the
; window's columns on either side of the map.
.proc shade_row
.a16
.i16
    lda f:SHADE_ON
    bne on
    rts
on:
    jsr shade_restore
    lda strip_left
    beq rest
cell:
    lda [cells_ptr]
    and cell_mask
    jsr cell_replaced
    jsr shade_word
    sta f:SHADE_ROW, x
    inx
    inx
    txa
    and #(WINDOW_COLS * 2 - 1)
    tax
    lda strip_ofs
    eor #$0002                  ; the other half of the block, across
    sta strip_ofs
    and #$0002
    bne same
    lda cell_bytes
    jsr ptr_more                ; to the next block over
same:
    dec strip_left
    bne cell
rest:
    lda #WINDOW_COLS
    sec
    sbc f:SHADE_LEFT
    beq done
    sta strip_left
blank:
    lda f:SHADE_BLANK
    sta f:SHADE_ROW, x
    inx
    inx
    txa
    and #(WINDOW_COLS * 2 - 1)
    tax
    dec strip_left
    bne blank
done:
    rts
.endproc
.endif

; What has to be redrawn this frame: the rows and the columns the camera just
; uncovered.
;
; **It is up to two per axis per tick, and that is measured.** On the same axis
; two things add up: the hero at speed 6 walks 8 px per frame
; —`half_step_per_speed` goes up to 64 eighths— and a `PanScreen` at speed 6
; moves the camera another 8 —`2 << 6` sixteenths—. Sixteen pixels are two
; 8-pixel cells. The hero's jump does not get there: the longest in the game is
; five cells in eleven frames, 7.3 px per frame.
;
; Until 2026-09-22 this drew **only one** and recorded `win_row` as if it had
; drawn all the ones the camera skipped, with a comment saying the camera never
; moved more than two pixels. The skipped row stayed wrong **forever**, because
; the window is a torus and nobody overwrites that slot again until 32 rows
; later: the map looked shifted one or two cells relative to the collision, and
; any teleport fixed it because it refills the whole window. taro found it
; playing, after the Neon Vipers cutscene.
;
; And if the camera ever jumped more than two —today it does not—, `win_row`
; **falls behind** instead of lying: what is missing gets drawn on the
; following ticks and the offset heals by itself. What is seen meanwhile is the
; screen edge lagging, which lasts as long as the jump does and not forever.
.proc stream_map
.a8
.i16
    rep #$20
.a16
    stz col_addr
    stz row_addr
    stz col_addr_b
    stz row_addr_b
    ; Two calls and not a loop with a counter: `build_row` and `build_column`
    ; use Y to read the blocks, so the counter would have to live in RAM, and
    ; "two per tick" reads better here than in a constant.
    ;
    ; **The columns before the rows**, because a row and a column that
    ; come in on the same tick —the camera going diagonally, which crosses
    ; both on the same frame— share one cell, and the strip uploaded last
    ; is the one that stays there: `push_strips` uploads the rows last, so
    ; the row has to be the one right at that cell. Built after the
    ; columns, it is built for the window's columns after their step; the
    ; column, built for the rows before theirs, has the row that left at
    ; that slot, which the row then covers. Until 2026-12-20 the rows went
    ; first, so each row had, at the slot of a column coming in on the
    ; left, the cell 64 columns to the right —past the map's edge, black—
    ; and covered the column's right one: a staircase of wrong cells, one a
    ; row, that taro saw in The Frozen World's intro and nothing rewrote
    ; until the window came round again (`test_camera.py` in the test
    ; game, going up and to the left).
    jsr one_column
    jsr one_column
    jsr one_row
    jsr one_row
    ; A `TileSubstitution` this tick: what the screen shows of the window,
    ; for the next vblank. After the camera's strips, so that it is built
    ; around the window this frame shows: see `sub_bulk`.
    jsr sub_bulk
    ; And what it leaves for later: one column of the window, and only if
    ; the camera did not take any this frame —both addresses at zero means
    ; none is built—. See `sub_refresh`.
    lda sub_refresh
    beq no_refresh
    lda col_addr
    ora col_addr_b
    bne no_refresh
    dec sub_refresh
    lda win_col
    sec
    sbc #MARGIN_COLS            ; the same range `fill_window` builds
    clc
    adc sub_refresh
    tax
    jsr build_column
no_refresh:
    sep #$20
.a8
    rts
.endproc

; --- a `TileSubstitution`, all at once ---------------------------------------
;
; RM2k redraws its spriteset when a tile is substituted, and the whole
; screen changes from one frame to the next. Here the tilemap in VRAM does
; not rewrite itself, and until 2026-11-20 the window was redone one
; column a frame —`sub_refresh`, then 64 frames—: the screen changed in a
; sweep from right to left, over the 33 columns it shows. taro saw it on
; Zounds' spikes.
;
; So the tick that substitutes builds **every column the screen shows**,
; both halves of the 33 and of the block that sticks out —34 from an even
; column, 17 blocks across—, into `SUB_BUF`, and the next vblank uploads
; them all, one DMA a column (`sub_upload` in vblank.s). Only the layers
; that change, one a tick: `sub_layers` compares the blocks.
;
; **What it costs, measured** on A Blurred Line's map 6 (2026-11-20, the
; cases of `test_substitution.py`, snes9x and bsnes alike): building one
; column with `build_column` is about 19 lines of CPU, so the screen's 33
; that way are some 620, two frames and a half the game would stand still.
; Built a block at a time, as here —the grid and the substitution table
; read once a block and not four times—, a layer is ~277 lines: the tick
; that substitutes lasts one frame more, once. The upload is 34 DMAs of 64
; bytes, 20 lines of the vblank's 37 —from line 232 to 252, and that
; vblank's work ended on 257—. Both layers do not fit in one vblank, so
; when a substitution changes both —an upper tile drawn into the
; background, or two substitutions in one tick— the background goes first
; and the upper layer is built on the next tick and goes up a vblank
; later: one frame shows the background changed and the layer above not
; yet.
;
; **The 32 rows of a column are the window's from `win_row`'s block**, not
; from `win_row` as in `build_column`: with `win_row` odd, the column holds
; from the row above the screen to the one before its last spare row. The
; screen shows 29, and the three spare rows are rebuilt by `one_row` as they
; come in, so what is there does not matter; and that way every block is
; whole and there is no half to leave out.
;
; **The buffer is the load buffer's start**, `LZ2_BUFFER`, free on the map
; once it is loaded, below what a page carries from another map
; (`CODE_CARRY`). Two others use that stretch while the map runs: a battle
; animation's frames and the sprites a big picture moves. While either is there it
; waits, and before taking it it empties the animation's buffer, whose next
; frame would erase the last one's tiles from what was there: see
; `anim_buf_clear`. A `.define` and not a symbol, like the text layer's
; stage: it is the load buffer, not a new tenant of the WRAM.
;
; What it does not do: a map that loops —`wrap.s`— reads its grid through
; `map_index`, and there it falls back to `sub_refresh`'s sweep. The
; margins —`MARGIN_COLS` on each side, which the screen shake uncovers— are
; left to `sub_refresh` too, which redoes the 41 columns of `fill_window`'s
; range afterwards, one a frame: the screen's 33 again, to the same words.
SUB_COLS = 34
SUB_BLOCKS = SUB_COLS / 2
SUB_LAYER_BYTES = SUB_COLS * WINDOW_ROWS * 2
.define SUB_BUF LZ2_BUFFER
.assert SUB_BUF + SUB_LAYER_BYTES <= CODE_CARRY, error, "a substitution's columns would overwrite the carried bytecode"
SUB_BG    = $01                 ; `SUB_WANT` and `SUB_SEND`: the background
SUB_ABOVE = $02                 ; and the upper layer
.pushseg
.segment "FARBSS"
SUB_WANT:  .res 1               ; the layers a substitution changed, to build
SUB_SEND:  .res 1               ; the layers in `SUB_BUF`, for the vblank
SUB_COL:   .res 2               ; the window column of `SUB_BUF`'s first
SUB_LAYER: .res 2               ; 0 or 8: the half of the record being built
SUB_SLOT:  .res 2               ; the block row's top slot, in bytes
SUB_REAL:  .res 2               ; the block columns inside the map, * 128
SUB_INMAP: .res 2               ; the block rows inside the map, left
SUB_ROWS:  .res 2               ; the block rows left
SUB_ROWP:  .res 3               ; the grid row's first block, for the slow path
.popseg

; From `stream_map`, A16. Nothing unless a substitution marked a layer.
.proc sub_bulk
.a16
.i16
    lda f:SUB_WANT
    and #$00FF
    bne wanted
    rts
wanted:
    sep #$20
.a8
    lda f:BIG_FLAGS
    lsr a                       ; BIG_ON: the buffer has its tilemap, and
    bcc :+                      ; the map is not on screen. `brl` because
    brl wait                    ; with wrap_maps assembled the loop's path
:   lda f:ANIMB_ACTIVE          ; puts `wait` past a short branch's reach
    beq :+
    brl wait                    ; the buffer has its frames
:
.ifdef wrap_maps
    lda f:WRAP_ON
    beq no_loop
    lda #0                      ; a map that loops: the sweep
    sta f:SUB_WANT
    rep #$20
.a16
    lda #WINDOW_COLS
    sta sub_refresh
    rts
.a8
no_loop:
.endif
    ; The layers that are not the blocks': the upper one when a panorama
    ; is BG2 —see `push_one_column`—, and a painted map's background.
    lda f:PANO_ON
    cmp #3
    bne pano_checked
    lda f:SUB_WANT
    and #<~SUB_ABOVE
    sta f:SUB_WANT
pano_checked:
.ifdef paint_table
    lda f:PAINT_ON
    beq paint_checked
    lda f:SUB_WANT
    and #<~SUB_BG
    sta f:SUB_WANT
paint_checked:
.endif
    ; One layer a tick: the background first. `SUB_SEND` says which one
    ; the buffer holds, and the vblank right after this tick takes it.
    lda f:SUB_WANT
    beq wait                    ; nothing of the blocks is on screen
    lsr a                       ; SUB_BG
    lda #SUB_BG
    bcs chosen
    lda #SUB_ABOVE
chosen:
    sta f:SUB_SEND
.if ::MESSAGE_FRAMES > 0
    jsl f:beside_stale          ; what is beside a frame, read again: keeps A
.endif
    eor f:SUB_WANT
    sta f:SUB_WANT              ; the other one, if any, on the next tick
    lda f:ANIMB_PREV + 2
    beq anim_free
    jsl f:anim_buf_clear        ; its last frame's tiles are about to go
anim_free:
    rep #$20
.a16
    lda win_col
    and #$FFFE                  ; the block's left half
    sta f:SUB_COL
    lda f:SUB_SEND
    lsr a                       ; SUB_BG: the record's first half
    lda #0
    bcs layer_chosen
    lda #8                      ; the upper layer's: see `blocks8_ptr`
layer_chosen:
    sta f:SUB_LAYER
    jsr sub_build_layer
    lda #(VIEW_COLS + 2 * MARGIN_COLS)
    sta sub_refresh             ; and the margins, afterwards
    rts
.a8
wait:
    rep #$20
.a16
    rts
.endproc

; One layer into `SUB_BUF`, with `SUB_LAYER` saying which half of each
; record. Block row by block row: X walks the buffer —a block's top-left
; word at `SUB_BUF + X`; its top-right 64 bytes on, in the next column; its
; bottom ones a slot down— and Y the grid's row, `[cells_ptr], y`. A16 in
; and out.
.proc sub_build_layer
.a16
.i16
    lda win_row
    lsr a
    sta temp                    ; the window's top block row
    lda map_ch
    lsr a
    sec
    sbc temp
    sta f:SUB_INMAP
    lda win_row                 ; that row's top slot, in bytes: (2 * block
    and #$001E                  ; row) mod 32, two bytes a slot
    asl a
    sta f:SUB_SLOT
    lda f:SUB_COL
    lsr a
    sta temp                    ; the first block column
    lda map_cw
    lsr a
    sec
    sbc temp                    ; the block columns inside the map
    bpl some
    lda #0
some:
    cmp #SUB_BLOCKS
    bcc counted
    lda #SUB_BLOCKS
counted:
    xba                         ; * 256
    lsr a                       ; * 128: a block column in the buffer
    sta f:SUB_REAL
    jsr ptr_from_cells          ; the window's top block row
    lda temp
    jsr cells_to_bytes
    jsr ptr_more                ; at its first block
    lda #(WINDOW_ROWS / 2)
    sta f:SUB_ROWS

row:
    lda f:SUB_SLOT
    tax                         ; the row's first block
    lda f:SUB_INMAP
    beq past_edge               ; below the map: all zeros
    bmi past_edge
    txa
    clc
    adc f:SUB_REAL
    sta temp + 2                ; where its blocks inside the map end
    cpx temp + 2
    beq past_edge               ; right of the map
    ; The grid's row crosses from bank $7E to $7F —see `ptr_more`— only
    ; on a grid of more than 32 KB, and then `[cells_ptr], y` would read
    ; past it: that row goes a block at a time, moving the pointer.
    lda cells_ptr
    clc
    adc #(SUB_BLOCKS * 2)
    bcs slow
    ldy #$0000
fast:
    lda [cells_ptr], y          ; the block, as the grid says
    sty temp
    jsr sub_block
    lda temp
    clc
    adc cell_bytes
    tay
    txa
    cmp temp + 2
    bcc fast
    bra past_edge

slow:
    lda cells_ptr
    sta f:SUB_ROWP
    sep #$20
.a8
    lda cells_ptr + 2
    sta f:SUB_ROWP + 2
    rep #$20
.a16
slow_block:
    lda [cells_ptr]
    jsr sub_block
    lda cell_bytes
    jsr ptr_more
    txa
    cmp temp + 2
    bcc slow_block
    lda f:SUB_ROWP
    sta cells_ptr
    sep #$20
.a8
    lda f:SUB_ROWP + 2
    sta cells_ptr + 2
    rep #$20
.a16

past_edge:
    ; What is past the map's edge, at zero: what `clear_tilemaps` leaves
    ; there and `build_column` never writes.
    lda f:SUB_SLOT
    clc
    adc #(SUB_BLOCKS * 128)
    sta temp + 2
zero:
    txa
    cmp temp + 2
    bcs row_done
    lda #0
    sta f:SUB_BUF, x
    sta f:SUB_BUF + 2, x
    sta f:SUB_BUF + 64, x
    sta f:SUB_BUF + 66, x
    txa
    clc
    adc #128
    tax
    bra zero

row_done:
    lda f:SUB_INMAP
    dec a
    sta f:SUB_INMAP
    lda strip_step_col
    jsr ptr_more                ; the next block row
    lda f:SUB_SLOT
    clc
    adc #4                      ; two slots further down
    and #(WINDOW_ROWS * 2 - 1)  ; the window wraps
    sta f:SUB_SLOT
    lda f:SUB_ROWS
    dec a
    sta f:SUB_ROWS
    beq built
    jmp row
built:
    rts
.endproc

; A block of the grid, in A, into `SUB_BUF + X` —its four words of the
; layer `SUB_LAYER` says—, and X on to the next block column. Y is not
; kept.
.proc sub_block
.a16
.i16
    and cell_mask
    jsr cell_replaced
    asl a
    asl a
    asl a
    asl a                       ; 16 bytes a record: see `build_column`
    ora f:SUB_LAYER
    tay
    lda [blocks_ptr], y
    sta f:SUB_BUF, x            ; top left
    iny
    iny
    lda [blocks_ptr], y
    sta f:SUB_BUF + 64, x       ; top right: the next column
    iny
    iny
    lda [blocks_ptr], y
    sta f:SUB_BUF + 2, x        ; bottom left: the next slot
    iny
    iny
    lda [blocks_ptr], y
    sta f:SUB_BUF + 66, x
    txa
    clc
    adc #128                    ; two columns of 32 slots
    tax
    rts
.endproc

; One more row, if the camera left one undrawn. `win_col` and `win_row` advance
; **one at a time** even if the camera jumped further: that way `build_row`'s
; block anchor stays valid step by step, and what could not be drawn in time
; stays pending instead of getting lost.
.proc one_row
.a16
.i16
    lda camera_y
    lsr a
    lsr a
    lsr a
    cmp win_row
    beq ready
    ; The `jsr` goes **after** the `bcs` and on both branches: placed before,
    ; the branch would look at a carry that went through a call. It is cheap
    ; not to have to prove that `save_row` does not touch it.
    bcs lowering
    jsr save_row                ; the previous strip, if any, to the spare
    lda win_row
    dec a
    sta win_row
    tax                         ; going up: the screen's top row comes in
    bra with_row
lowering:
    jsr save_row
    lda win_row
    inc a
    sta win_row
    clc
    adc #(VIEW_ROWS - 1)
    tax                         ; going down: the bottom one comes in
with_row:
    ; The block anchor follows the window's top row.
    phx
    lda win_row
    lsr a
    cmp win_block
    beq same_block
    pha
    bcs low_block
    jsr ptr_from_cells
    lda strip_step_col
    jsr ptr_minus
    jsr ptr_to_cells
    bra saves_block
low_block:
    jsr ptr_from_cells
    lda strip_step_col
    jsr ptr_more
    jsr ptr_to_cells
saves_block:
    pla
    sta win_block
same_block:
    plx
    jsr build_row               ; X is the row coming in
ready:
    rts
.endproc

; The mirror image, for the other axis.
.proc one_column
.a16
.i16
    lda camera_x
    lsr a
    lsr a
    lsr a
    cmp win_col
    beq ready
    bcs right                   ; the `jsr` after the branch: see `one_row`
    jsr save_column
    lda win_col
    dec a
    sta win_col
    sec
    sbc #MARGIN_COLS            ; going up: the left margin's comes in
    tax
    bra build
right:
    jsr save_column
    lda win_col
    inc a
    sta win_col
    clc
    adc #(VIEW_COLS - 1 + MARGIN_COLS)
    tax
build:
    jsr build_column
ready:
    rts
.endproc

; The row strip left built, to the spare in far RAM, so that `build_row` can
; reuse the buffer in this same tick.
;
; It is copied instead of having two sets of strips and letting `build_row`
; choose: `build_row`'s loop writes with `sta strip_row, x` and
; `stz strip_row, x`, and `stz` has no long indexed mode, so moving them to far
; RAM would cost it an `lda #0` per cell in the hot loop. The `mvn` is 256
; bytes at seven cycles and is paid **only** when the camera jumped two rows,
; which is rare.
.proc save_row
.a16
.i16
    lda row_addr
    beq ready                   ; none is built
    sta row_addr_b
.ifdef shade_maps
    jsl f:shade_save_row        ; and BG3's: shade.s
.endif
    ; The row's two strips are contiguous —see their `.res`—, so they go in a
    ; single `mvn`, which copies A + 1 bytes and leaves the data bank at the
    ; destination.
    ldx #.loword(strip_row)
    ldy #.loword(FAR_STRIP_ROW)
    lda #(WINDOW_COLS * 2 * 2 - 1)
    phb
    mvn #$00, #^FAR_STRIP_ROW   ; the BSS is visible from bank 0: it is the
    plb                         ; mirror of the WRAM below $2000
    stz row_addr                ; the buffer is free
ready:
    rts
.endproc

.proc save_column
.a16
.i16
    lda col_addr
    beq ready
    sta col_addr_b
.ifdef shade_maps
    jsl f:shade_save_column     ; and BG3's: shade.s
.endif
    ldx #.loword(strip_col)
    ldy #.loword(FAR_STRIP_COL)
    lda #(WINDOW_ROWS * 2 * 2 - 1)
    phb
    mvn #$00, #^FAR_STRIP_COL
    plb
    stz col_addr
ready:
    rts
.endproc

; Fills the whole window from scratch: the 64 columns, one by one. It runs with
; the screen off, at startup, and it is the only moment when that much tilemap
; is written at once.
; The map's two tilemaps —the background and the upper layer— at zero, and the
; four strips they are filled with.
;
; `build_column` and `build_row` **skip** whatever falls outside the map, and
; the strips are only written as far as the map reaches. At boot that leaves
; zeros, which is the empty cell and shows black, because the reset cleared
; all of VRAM. After a teleport or a door, on the other hand, it left whatever
; the previous map had put there: `ShakeScreen` against the edge uncovers it,
; since it moves the screen past the first column. Step 9e found it, when the
; `shake-edge` and `tram-viaje` cases switched to reaching their map with a
; `Teleport` instead of starting there.
;
; It runs with the screen in forced blanking, which is how every map load
; runs: it is two 4 KB DMAs to VRAM.
.proc clear_tilemaps
.a8
.i16
    lda #$80
    sta VMAIN                   ; advance one word after the high byte
    rep #$20
.a16
    lda f:FAR_VRAM_MAP
    tax
    sep #$20
.a8
    jsr zero_to_tilemap
    ldx #VRAM_ABOVE_MAP
    jsr zero_to_tilemap
.ifdef paint_table
    jsl f:paint_clear           ; a painted map's, at its blank tile
.endif
.ifdef shade_maps
    jsl f:shade_clear           ; and BG3's, on a map with shades: shade.s
.endif
    ldx #$0000
strips:
    stz strip_col, x            ; all four are contiguous: see their .res
    inx
    cpx #(WINDOW_ROWS * 2 * 2 + WINDOW_COLS * 2 * 2)
    bne strips
    rts
.endproc

; A tilemap of two 32x32 screens, from VRAM word X, to zero.
.proc zero_to_tilemap
.a8
.i16
    stx VMADDL
    ldx #.loword(zero)
    stx A1T0L
    lda #^zero
    sta A1B0
    ldx #(32 * 32 * 2 * 2)      ; two screens, in words
    stx DAS0L
    lda #$09                    ; two registers, word at a time, fixed source
    sta DMAP0
    lda #$18
    sta BBAD0                   ; destination: VMDATAL
    lda #$01
    sta MDMAEN
    rts
.endproc

.proc fill_window
.a8
.i16
    jsr window_start
    jmp fill_columns
.endproc

; Where the window starts and the pointer to its first block row, which the
; hero's pointer and the streaming read: the first half of `fill_window`,
; apart because a load inside a fade leaves the columns for its black ticks
; —see `tail_pump`— and needs this now.
.proc window_start
.a8
.i16
    lda #0                      ; a substitution's columns, built or to
    sta f:SUB_WANT              ; build, are what this fills anyway: see
    sta f:SUB_SEND              ; `sub_bulk`
    rep #$20
.a16
    stz col_addr
    stz row_addr
    stz col_addr_b              ; and the spare ones: everything is filled from
    stz row_addr_b              ; scratch here, so anything half built is useless
    lda map_width
    jsr cells_to_bytes
    sta strip_step_col          ; the size of a block row, in bytes

    lda camera_x
    lsr a
    lsr a
    lsr a
    sta win_col
    lda camera_y
    lsr a
    lsr a
    lsr a
    sta win_row
    lsr a
    sta win_block

    ; cells = the map's grid + win_block rows. It is added one at a time
    ; instead of multiplying: it happens only once and the 65816 does not
    ; multiply. The grid is in WRAM, where `lz2_grid` decompressed it when
    ; the map loaded, or in the cartridge: see rom_grid.s.
.ifdef rom_grids
    lda f:grid_base
    sta cells_ptr
    sep #$20
.a8
    lda f:grid_base + 2
    sta cells_ptr + 2
    rep #$20
.a16
.else
    lda #.loword(GRID)
    sta cells_ptr
    sep #$20
.a8
    lda #^GRID
    sta cells_ptr + 2
    rep #$20
.a16
.endif
    ldx win_block
    beq no_rows
sum:
    lda strip_step_col
    jsr ptr_more
    dex
    bne sum
no_rows:
    jsr ptr_to_cells
    sep #$20
.a8
    rts
.endproc

; And the second half: the 64 columns, and the panorama's ring.
.proc fill_columns
.a8
.i16
.ifdef shade_maps
    ; BG3's tilemap first, at its blank cell: a battle took it, and its
    ; columns do not reach past the map. See shade.s.
    jsl f:shade_clear
.endif
    rep #$20
.a16
    lda win_col
    sec
    sbc #MARGIN_COLS            ; with the left margin; `build_column` skips
    sta temp + 2                ; the negative columns
    ldy #WINDOW_COLS
column:
    phy
    ldx temp + 2
    jsr build_column
    sep #$20
.a8
    jsr push_strips
    rep #$20
.a16
    inc temp + 2
    ply
    dey
    bne column
    sep #$20
.a8
.if ::MESSAGE_FRAMES > 0
    jsl f:beside_stale          ; and what is beside a frame, read again
.endif
    ; And the panorama's ring, if the map shows it: see pano.s.
    jsl f:pano_fill
.ifdef paint_table
    jsl f:paint_load            ; and a painted map's slots: see painted.s
.endif
    rts
.endproc

; One column of the window, X —A16—, built and uploaded at once, with the
; screen off; `tail_pump` calls it, from bank $C0. Returns with A8.
.proc window_column_l
.a16
.i16
    jsr build_column
    sep #$20
.a8
    jsr push_strips
    rtl
.endproc

; `clear_tilemaps` for `tail_pump`.
.proc clear_tilemaps_l
.a8
.i16
    jsr clear_tilemaps
    rtl
.endproc

; `hdma_mask` and `row_buf_table` **used to live here** and moved down to
; RODATA on 2026-09-13, each separately and on the same day: see `bank1.s`.
; The HDMA reads from wherever `A1B3` says, so it does not need bank 0, and the
; compositor indexes it with X, which does have a long mode. `hdma_mask` is
; the `mask_*` of message_place.s since 2026-10-04.

