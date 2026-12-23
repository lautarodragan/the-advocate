.segment "FAR4"
.a8
.i16

; --- the painted maps --------------------------------------------------------
;
; A map whose panorama is the map itself —fixed to it, with nothing of the
; ChipSet over it— is a painting, and the converter gives it a way of its
; own: `Way::Painted` in Wally. The painting goes in BG1, in mode 1, at 4
; bits, **one tile per 8x8 cell and no grouping**: a painting of 640x480 has
; 4,800 cells, almost all different, and grouped into what VRAM holds it was
; a mosaic of the wrong cells.
;
; **VRAM holds only the cells the screen can show**, and a row more. The
; screen is 256x224, so with the scroll halfway through a cell it shows 33
; columns and 29 rows: cell (x, y) lives in slot `(y mod 30) + 30 * (x mod
; 33)` —`PAINT_COLUMNS` and `PAINT_ROWS`, which the converter writes—, and no
; two cells on screen share one. When the camera crosses a column, the one
; coming in goes over the one that just left; a row is uploaded ahead, into
; the spare one: see `paint_tick`. A column is one run of slots, so it goes
; in one DMA or two; a row is 33 tiles of 32 bytes, one DMA each.
;
; **The cartridge carries each distinct cell of a map once**, and the map a
; word per cell: its number —`paint_pieces` and the columns' numbers, see
; `paint_table` in `panorama.rs` of rm2k-snes-mapdata—. Most of a painting
; made of tiles repeats. A row's tiles go up from
; there, one DMA each as they always did; a column's are gathered first, by
; DMA through the WRAM port into `PAINT_COL`, outside the vblank, so that in
; it the column is still one run and one DMA or two —`paint_stage`—.
;
; The tilemap is the map's moving window —`build_column` and `build_row`
; build it as always, and `paint_column` and `paint_row` overwrite what goes
; to BG1 with the painting's cells: their palette and priority from the
; cartridge, and the slot by where the cell is—, and its scroll the map's.
; The blocks are still the map's, for the passability and the layer above.
;
; Each frame `paint_tick` looks at where the screen starts, decides which
; row and which columns come in, and leaves the DMAs in `PAINT_Q`;
; `paint_flush` uploads them in the vblank and takes what they cost out of
; the poses' budget.
;
; **A `ChangePBG` swaps the painting** for another of the map's, which the
; converter drew in the same palettes, each cell in the same one: what
; changes is the cells' tiles, in the stretches the record lists, and nothing
; else. `paint_swap` changes the record, which every column and row that
; comes in reads from then on, and `paint_refresh` uploads the stretches in
; view over the painting before, in what each vblank has to spare, with the
; screen on and the game running: a door in two frames, a whole screen in
; some fifteen, from left to right, and never black. RM2k swaps it from one
; frame to the next; the console's whole screen is 31 KB, five vblanks of
; nothing else. Only a cartridge with such a map assembles it, `paint_swaps`.
;
; **Only a cartridge with a painted map assembles any of this**: without
; `paint_table` in the `.inc` the file is empty, and so are the calls to it,
; so the cartridges without one come out byte for byte as before.
;
; Everything here is reached with `jsl` and goes back with `rtl`, and calls
; nothing of its bank but its own, so it goes in whichever has room: `FAR4`
; since 2026-12-23, when the test game's `release` had 319 bytes of `FAR3`
; left and 5,682 here.


.ifdef paint_table

; The state, in far RAM.
.pushseg
.segment "FARBSS"
PAINT_ON: .res $20            ; 1 while the loaded map is painted, else 0
.popseg
PAINT_ENT  = PAINT_ON + $01            ; word: its record, an offset into paint_table
PAINT_TX   = PAINT_ON + $03            ; word, signed: the first column the slots hold
PAINT_TY   = PAINT_ON + $05            ; word: and the first row
PAINT_QN   = PAINT_ON + $07            ; word: bytes of `PAINT_Q` waiting, 0 none
PAINT_COST = PAINT_ON + $09            ; what they take from the poses' budget
PAINT_ARG  = PAINT_ON + $0A            ; word: the column or row a strip is built for
PAINT_T    = PAINT_ON + $0C            ; eight words of scratch
PAINT_M    = PAINT_ON + $1C            ; and two for `mul16`, `mod8` and `times_rows`
PAINT_END  = PAINT_ON + $20
; And the row being uploaded ahead: see `paint_tick`.
.pushseg
.segment "FARBSS"
PAINT_JOB: .res 11          ; word: the row being uploaded, $FFFF none
.popseg
PAINT_JK    = PAINT_JOB + $02           ; word: how many of its 33 columns are up
PAINT_LASTY = PAINT_JOB + $04           ; word: last frame's camera, down
PAINT_DIR   = PAINT_JOB + $06           ; 0 the camera last went down, 1 up
PAINT_SP    = PAINT_JOB + $07           ; word: bytes of `PAINT_COL` gathered
PAINT_PB    = PAINT_JOB + $09           ; word: the map's first piece, times four
PAINT_END2  = PAINT_JOB + $0B
.assert PAINT_END2 <= PAINT_JOB + 11, error, "the painted maps' row overflows its block"
; Tiles of the row ahead a frame: a row in three frames, and the camera
; crosses one every four at the walk's two pixels a frame.
PAINT_STEP  = 11
; And the queue, at the end of the grid's bank: the grid of a painted map is
; a few kilobytes —the converter checks it does not pass `PAINT_ROOM`, its
; number in the `.inc`— and the queue lasts from one tick to the next
; vblank. Eight bytes an entry: the VRAM word, the source's low word and
; bank, a spare byte and the length.
PAINT_Q     = GRID + PAINT_ROOM
PAINT_Q_MAX = 40
; And behind it the columns a tick gathers, two at most: see `paint_tick`.
PAINT_COL   = PAINT_Q + PAINT_Q_MAX * 8
PAINT_COL_BYTES = 2 * PAINT_ROWS * 32
.assert PAINT_COL + PAINT_COL_BYTES <= GRID_END, error, "the painted maps' columns go past the grid's bank"

.ifdef paint_swaps
; The swap under way: see `paint_swap` and `paint_refresh`.
.pushseg
.segment "FARBSS"
PAINT_BASE: .res 2              ; word: the map's first record, as `PAINT_ENT`
PAINT_LEFT: .res 2              ; word: how many changes are still to go up, 0 none
PAINT_NEXT: .res 2              ; word: the one that goes next, in bytes of its table
PAINT_SPARE: .res 2             ; word: what is left of this frame's, see `paint_refresh`
PAINT_FROM: .res 2              ; word: the first row it may write
PAINT_TO:   .res 2              ; word: and the one past the last
PAINT_WAS:  .res 2              ; word: the painting every slot had before the swap
                                ; under way, $FF if they were of several
.popseg
; What a swap may take of a vblank, in twentieths of a pose's time: a DMA is
; four of them and each 32 bytes one, which is what a column —two DMAs of 960
; bytes, two poses— and a row's tiles —four to a pose— measured.
PAINT_POSE  = 20
PAINT_SHARE = 4 * PAINT_POSE    ; four poses of the five
.endif

; The fields of a `paint_table` record: see `panorama.rs` in
; rm2k-snes-mapdata.
PR_MAP     = 0
PR_W       = 2
PR_H       = 4
PR_ATTRS   = 6
PR_COLUMNS = 9
PR_VRAM    = 12
PR_BLANK   = 14
PR_PIECES  = 16
PR_CHANGES = 18                 ; these three with `paint_swaps` only
PR_IMAGES  = 21
PR_CHANGES_N = 22

; Looks the map being entered up in `paint_table`, with `map_current` set.
; From `load_map_data`, right after `pano_find`.
.proc paint_find
.a8
.i16
    php
    rep #$30
.a16
    ldx #0
other:
    lda f:paint_table + PR_MAP, x
    cmp #$FFFF
    beq none
    cmp map_current
    beq found
    txa
    clc
    adc #PAINT_STRIDE
    tax
    bra other
none:
    sep #$20
.a8
    lda #0
    sta f:PAINT_ON
    plp
    rtl
.a16
found:
    txa
    sta f:PAINT_ENT
    lda f:paint_table + PR_PIECES, x
    sta f:PAINT_PB
    lda #0
    sta f:PAINT_QN
.ifdef paint_swaps
    sta f:PAINT_LEFT
    sta f:PAINT_NEXT
    sta f:PAINT_WAS
    txa
    sta f:PAINT_BASE
    sep #$20
.a8
    ; Its first painting, or the one the saved game left: see `pano_find`.
    lda f:PANO_IMG
    jsr paint_at
.endif
    sep #$20
.a8
    lda #1
    sta f:PAINT_ON
    plp
    rtl
.endproc

.ifdef paint_swaps
; Painting A of the map: into `PANO_IMG`, which the saved game carries, and
; its record into `PAINT_ENT`; one the map does not have —a saved game's from
; another build— is its first. Clobbers X.
.proc paint_at
.a8
.i16
    pha
    rep #$20
.a16
    lda f:PAINT_BASE
    tax
    sep #$20
.a8
    pla
    cmp f:paint_table + PR_IMAGES, x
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
    sta f:PAINT_T
    asl a
    clc
    adc f:PAINT_T               ; PAINT_STRIDE
    adc f:PAINT_BASE
    sta f:PAINT_ENT
    sep #$20
.a8
    rts
.endproc
.assert PAINT_STRIDE = 24, error, "paint_at multiplies by PAINT_STRIDE with shifts"

; `OP_PANORAMA`'s picture, in A, on a painted map, from `pano_change`: see the
; top of the file. The one shown, `PANO_KEEP_IMAGE` and one the map does not
; have leave everything as it is. With the screen black already, all of it
; at once in forced blank, as `pano_image` does; not under a big picture,
; which has the slots' VRAM and gives it back with a `paint_load`. A8, I16;
; clobbers X and Y.
.proc paint_swap
.a8
.i16
    cmp f:PANO_IMG
    beq same
    pha
    rep #$20
.a16
    lda f:PAINT_BASE
    tax
    sep #$20
.a8
    pla
    cmp f:paint_table + PR_IMAGES, x
    bcs same                    ; `PANO_KEEP_IMAGE` too
    pha
    lda f:PANO_IMG
    sta f:PAINT_WAS             ; its high byte stays at zero
    pla
    jsr paint_at
    lda f:BIG_FLAGS
    lsr a                       ; BIG_ON
    bcs live
    lda f:brightness
    bne live
    lda #$80
    sta f:INIDISP               ; what follows writes VRAM by DMA
    jsl f:paint_load
    rtl
live:
    ; What the slots have now: the painting before's, or no single one's if it
    ; was still going up. Then every stretch goes, from the one that was
    ; next: a game that swaps faster than they go up still gets to them all.
    rep #$20
.a16
    lda f:PAINT_LEFT
    beq whole
    lda #$00FF
    sta f:PAINT_WAS
whole:
    lda f:paint_table + PR_CHANGES_N, x
    sta f:PAINT_LEFT
    ; The row going up ahead, from its start: its first tiles were the
    ; painting before's.
    lda #0
    sta f:PAINT_JK
    sep #$20
.a8
same:
    rtl
.endproc
.assert PANO_KEEP_IMAGE = $FF, error, "paint_swap takes PANO_KEEP_IMAGE as past every painting"
.endif

; --- arithmetic ------------------------------------------------------------

; A times `PAINT_M + 2`, into A: the low sixteen bits. Keeps X and Y.
.proc paint_mul16
.a16
.i16
    phx
    sta f:PAINT_M               ; what shifts out from the top
    lda #0
    ldx #16
shift:
    asl a
    pha
    lda f:PAINT_M
    asl a
    sta f:PAINT_M
    pla
    bcc no_add
    clc
    adc f:PAINT_M + 2
no_add:
    dex
    bne shift
    plx
    rts
.endproc

; A mod the byte at `PAINT_M + 2`, into A, by the console's divider. A is
; not negative. Keeps X and Y.
.proc paint_mod8
.a16
.i16
    sta f:WRDIVL
    sep #$20
.a8
    lda f:PAINT_M + 2
    sta f:WRDIVB                ; sixteen cycles
    rep #$20
.a16
    nop
    nop
    nop
    nop
    nop
    nop
    nop
    nop
    lda f:RDMPYL                ; the remainder
    rts
.endproc

; A times 30, `PAINT_ROWS`: a column of slots' first one. Keeps X and Y.
.assert PAINT_ROWS = 30, error, "paint_times_rows multiplies by 30"
.proc paint_times_rows
.a16
.i16
    sta f:PAINT_M
    asl a
    asl a
    asl a
    asl a
    asl a                       ; 32
    sec
    sbc f:PAINT_M
    sec
    sbc f:PAINT_M               ; 30
    rts
.endproc

; --- the tilemap ---------------------------------------------------------------

; The map's tilemap, with the screen off, at the blank tile's entry and not
; at zero, which is slot 0 —a cell of the painting—: past the map's edges
; and under a map smaller than the screen. From `clear_tilemaps`, after it
; set it to zero. The entry is not two equal bytes, so it goes in two DMAs,
; the low bytes and the high ones, each from the record's own word.
.proc paint_clear
.a8
.i16
    lda f:PAINT_ON
    bne on
    rtl
on:
    php
    phb
    pea $0000
    plb
    plb
    rep #$20
.a16
    lda f:FAR_VRAM_MAP
    sta VMADDL
    lda f:PAINT_ENT
    clc
    adc #.loword(paint_table + PR_BLANK)
    sta A1T0L
    lda #(WINDOW_COLS * WINDOW_ROWS)
    sta DAS0L
    sep #$20
.a8
    lda #^paint_table
    sta A1B0
    stz VMAIN                   ; the address moves after the low byte
    lda #$08                    ; one register, fixed source
    sta DMAP0
    lda #$18
    sta BBAD0
    lda #$01
    sta MDMAEN
    rep #$20
.a16
    lda f:FAR_VRAM_MAP
    sta VMADDL
    inc A1T0L                   ; the high byte
    lda #(WINDOW_COLS * WINDOW_ROWS)
    sta DAS0L
    sep #$20
.a8
    lda #$80                    ; and after the high one
    sta VMAIN
    lda #$19
    sta BBAD0
    lda #$01
    sta MDMAEN
    plb
    plp
    rtl
.endproc

; `cells_ptr` at the record's cell bytes, plus A. `cells_ptr` is free here:
; `build_column` and `build_row` set it from `cells` every time they start,
; and nobody reads it after them. Sixteen bits; X is the record's offset
; after it.
.proc paint_attrs_at
.a16
.i16
    pha
    lda f:PAINT_ENT
    tax
    pla
    clc
    adc f:paint_table + PR_ATTRS, x
    sta cells_ptr
    sep #$20
.a8
    lda f:paint_table + PR_ATTRS + 2, x
    sta cells_ptr + 2
    rep #$20
.a16
    rts
.endproc

; The blank tile's entry in all of a strip of A bytes at X —`strip_col` or
; `strip_row`, which are in bank 0—: what the cells past the map show.
.proc paint_blank_strip
.a16
.i16
    lsr a
    tay                         ; in words
    phx
    lda f:PAINT_ENT
    tax
    lda f:paint_table + PR_BLANK, x
    plx
blank:
    sta f:$000000, x
    inx
    inx
    dey
    bne blank
    rts
.endproc

; Column `PAINT_ARG` of the painting into `strip_col`, over what
; `build_column` put there from the blocks: the same rows, from `win_row`,
; as many as it built, and the blank tile on the rest. From the end of
; `build_column`, only if it built one.
.proc paint_column
.a16
.i16
    php
    sep #$20
.a8
    lda f:PAINT_ON
    bne on
    plp
    rtl
on:
    rep #$30
.a16
    ldx #.loword(strip_col)
    lda #(WINDOW_ROWS * 2)
    jsr paint_blank_strip
    ; The cell's byte: column * H + win_row.
    lda f:PAINT_ENT
    tax
    lda f:paint_table + PR_H, x
    sta f:PAINT_M + 2
    lda f:PAINT_ARG
    jsr paint_mul16
    clc
    adc win_row
    jsr paint_attrs_at
    ; The slot of the column's first row: 30 * (x mod 33) + (y mod 30).
    lda #PAINT_COLUMNS
    sta f:PAINT_M + 2
    lda f:PAINT_ARG
    jsr paint_mod8
    jsr paint_times_rows
    sta f:PAINT_T + 2
    lda #PAINT_ROWS
    sta f:PAINT_M + 2
    lda win_row
    jsr paint_mod8
    sta f:PAINT_T + 4           ; y mod 30, which walks
    ; As many rows as `build_column`: the window's, or what is left of the
    ; map.
    lda map_ch
    sec
    sbc win_row
    cmp #WINDOW_ROWS
    bcc short
    lda #WINDOW_ROWS
short:
    sta f:PAINT_T + 6
    lda win_row
    and #(WINDOW_ROWS - 1)
    asl a
    tax
    ldy #0
row:
    lda [cells_ptr], y
    and #$00FF
    xba
    clc
    adc f:PAINT_T + 2
    adc f:PAINT_T + 4
    sta f:strip_col, x
    iny
    inx
    inx
    txa
    and #(WINDOW_ROWS * 2 - 1)
    tax
    lda f:PAINT_T + 4
    inc a
    cmp #PAINT_ROWS
    bcc same_lap
    lda #0
same_lap:
    sta f:PAINT_T + 4
    lda f:PAINT_T + 6
    dec a
    sta f:PAINT_T + 6
    bne row
    plp
    rtl
.endproc

; Row `PAINT_ARG` of the painting into `strip_row`, over what `build_row`
; put there: the same columns, from `win_col - MARGIN_COLS`; the ones inside
; the map, and the blank tile on the rest. From the end of `build_row`, only
; if it built one.
.proc paint_row
.a16
.i16
    php
    sep #$20
.a8
    lda f:PAINT_ON
    bne on
    plp
    rtl
on:
    rep #$30
.a16
    ldx #.loword(strip_row)
    lda #(WINDOW_COLS * 2)
    jsr paint_blank_strip
    lda f:PAINT_ENT
    tax
    lda f:paint_table + PR_H, x
    sta f:PAINT_T + 8           ; between two columns' bytes
    ; The first column inside the map.
    lda win_col
    sec
    sbc #MARGIN_COLS
    sta f:PAINT_T               ; the strip's first column
    bpl from_it
    lda #0
from_it:
    sta f:PAINT_T + 6           ; the first one drawn
    ; How many: up to the strip's end or the map's.
    lda f:PAINT_T
    clc
    adc #WINDOW_COLS
    cmp map_cw
    bcc to_strip
    lda map_cw
to_strip:
    sec
    sbc f:PAINT_T + 6
    beq none
    bpl some
none:
    brl done                    ; the whole strip falls outside the map
some:
    sta f:PAINT_T + 12          ; how many columns
    ; The cell's byte: column * H + row.
    lda f:PAINT_T + 8
    sta f:PAINT_M + 2
    lda f:PAINT_T + 6
    jsr paint_mul16
    clc
    adc f:PAINT_ARG
    jsr paint_attrs_at
    ; Its slot: 30 * (x mod 33) + (y mod 30).
    lda #PAINT_COLUMNS
    sta f:PAINT_M + 2
    lda f:PAINT_T + 6
    jsr paint_mod8
    sta f:PAINT_T + 10          ; x mod 33, which walks
    jsr paint_times_rows
    sta f:PAINT_T + 2
    lda #PAINT_ROWS
    sta f:PAINT_M + 2
    lda f:PAINT_ARG
    jsr paint_mod8
    sta f:PAINT_T + 4           ; y mod 30
    clc
    adc f:PAINT_T + 2
    sta f:PAINT_T + 2           ; the slot, which walks
    lda f:PAINT_T + 6
    and #(WINDOW_COLS - 1)
    asl a
    tax
    ldy #0
column:
    lda [cells_ptr], y
    and #$00FF
    xba
    clc
    adc f:PAINT_T + 2
    sta f:strip_row, x
    inx
    inx
    txa
    and #(WINDOW_COLS * 2 - 1)
    tax
    tya
    clc
    adc f:PAINT_T + 8
    tay
    ; The next column's slot: 30 further, or the first lap's.
    lda f:PAINT_T + 10
    inc a
    cmp #PAINT_COLUMNS
    bcc same_lap
    lda f:PAINT_T + 4
    sta f:PAINT_T + 2
    lda #0
    sta f:PAINT_T + 10
    bra next
same_lap:
    sta f:PAINT_T + 10
    lda f:PAINT_T + 2
    clc
    adc #PAINT_ROWS
    sta f:PAINT_T + 2
next:
    lda f:PAINT_T + 12
    dec a
    sta f:PAINT_T + 12
    bne column
done:
    plp
    rtl
.endproc

; --- the slots -------------------------------------------------------------------
;
; Scratch while a strip of slots is queued: `PAINT_T` + 0 the column, + 2
; how many or where they end, + 4 the row, + 6 the bytes, + 8 the VRAM word,
; + 10 and + 12 the source, + 14 a column of slots' first one.

; `cells_ptr` at the record's column table. Sixteen bits; X is the record's
; offset after it.
.proc paint_columns_at
.a16
.i16
    lda f:PAINT_ENT
    tax
    lda f:paint_table + PR_COLUMNS, x
    sta cells_ptr
    sep #$20
.a8
    lda f:paint_table + PR_COLUMNS + 2, x
    sta cells_ptr + 2
    rep #$20
.a16
    rts
.endproc

; One DMA into the queue at Y: the VRAM word at `PAINT_T + 8`, the source at
; `+ 10` and `+ 12`, the bytes at `+ 6`. Leaves Y past it.
.proc paint_enqueue
.a16
.i16
    tyx
    lda f:PAINT_T + 8
    sta f:PAINT_Q, x
    lda f:PAINT_T + 10
    sta f:PAINT_Q + 2, x
    lda f:PAINT_T + 12
    sta f:PAINT_Q + 4, x        ; the bank, and a spare byte
    lda f:PAINT_T + 6
    sta f:PAINT_Q + 6, x
    tya
    clc
    adc #8
    tay
    rts
.endproc

; `cells_ptr` at the number of column A's cell in row `PAINT_T + 4`: the
; column's pointer, from the record's table, plus a word a row. Keeps Y.
.proc paint_numbers_at
.a16
.i16
    phy
    pha
    jsr paint_columns_at
    pla
    sta f:PAINT_M               ; the column, times three
    asl a
    clc
    adc f:PAINT_M
    tay
    lda [cells_ptr], y
    pha
    iny
    iny
    lda [cells_ptr], y
    sep #$20
.a8
    sta cells_ptr + 2           ; the bank
    rep #$20
.a16
    lda f:PAINT_T + 4
    asl a
    clc
    adc 1, s
    sta cells_ptr               ; a column never crosses a bank
    pla
    ply
    rts
.endproc

; Where the map's cell number A is, into `PAINT_T + 10` and `+ 12`: its
; piece is the number's top six bits from the map's first, and in it 32
; bytes a cell. Keeps Y.
.proc paint_source_of
.a16
.i16
    pha
    and #(PAINT_PIECE_CELLS - 1)
    asl a
    asl a
    asl a
    asl a
    asl a
    sta f:PAINT_T + 10
    pla
    xba
    and #$00FC                  ; the piece times four
    clc
    adc f:PAINT_PB
    tax
    lda f:paint_pieces, x
    clc
    adc f:PAINT_T + 10
    sta f:PAINT_T + 10          ; a piece never crosses a bank
    lda f:paint_pieces + 2, x
    and #$00FF
    sta f:PAINT_T + 12
    rts
.endproc
.assert PAINT_PIECE_CELLS = 1024, error, "paint_source_of takes a cell's piece from its number's top six bits"

; Column `PAINT_T`'s cells from row `PAINT_T + 4`, `PAINT_T + 2` of them,
; gathered from the pieces into `PAINT_COL` at `PAINT_SP`, a DMA a cell
; through the WRAM port; `PAINT_T + 10` and `+ 12` at where they start, and
; `PAINT_SP` past them. Outside the vblank: the DMA is the CPU's, and nothing
; reads that port in an interrupt (see sound_effects.s). Keeps Y.
.proc paint_stage
.a16
.i16
    phy
    lda f:PAINT_T
    jsr paint_numbers_at
    lda f:PAINT_SP
    clc
    adc #.loword(PAINT_COL)
    sta f:PAINT_T + 10
    sta f:WMADDL
    lda #^PAINT_COL
    sta f:PAINT_T + 12
    phb
    pea $0000
    plb
    plb
    sep #$20
.a8
    lda #(^PAINT_COL & 1)
    sta WMADDH
    stz DMAP0                   ; one register, the source advancing
    lda #<WMDATA
    sta BBAD0
    rep #$20
.a16
    lda f:PAINT_T + 2
    pha                         ; 1, s: how many are left
    ldy #0
cell:
    lda [cells_ptr], y
    tax
    and #(PAINT_PIECE_CELLS - 1)
    asl a
    asl a
    asl a
    asl a
    asl a
    sta A1T0L
    txa
    xba
    and #$00FC                  ; the piece times four
    clc
    adc f:PAINT_PB              ; from the map's first
    tax
    lda f:paint_pieces, x
    clc
    adc A1T0L
    sta A1T0L
    lda #32
    sta DAS0L
    sep #$20
.a8
    lda f:paint_pieces + 2, x
    sta A1B0
    lda #$01
    sta MDMAEN
    rep #$20
.a16
    iny
    iny
    lda 1, s
    dec a
    sta 1, s
    bne cell
    pla
    plb
    lda f:PAINT_T + 2
    asl a
    asl a
    asl a
    asl a
    asl a
    clc
    adc f:PAINT_SP
    sta f:PAINT_SP
    ply
    rts
.endproc

; Slot A's VRAM word: the record's plus sixteen words a slot. Keeps X and Y.
.proc paint_slot_vram
.a16
.i16
    phx
    asl a
    asl a
    asl a
    asl a
    pha
    lda f:PAINT_ENT
    tax
    pla
    clc
    adc f:paint_table + PR_VRAM, x
    plx
    rts
.endproc

; Column A of the painting into its slots, the rows the slots hold
; —`PAINT_TY` on, inside the map—: one DMA, or two if the column of slots
; laps. Into the queue at Y, which it leaves past them; nothing if the
; column is outside the map.
.proc paint_enqueue_column
.a16
.i16
    sta f:PAINT_T               ; the column
    lda f:PAINT_ENT
    tax
    lda f:PAINT_T
    cmp f:paint_table + PR_W, x ; negative is past it too
    bcc inside
    rts
inside:
    ; The rows: from the first the slots hold, as many as fit in them and
    ; in the map.
    lda f:paint_table + PR_H, x
    sec
    sbc f:PAINT_TY
    bcc no_rows
    bne rows
no_rows:
    brl none
rows:
    cmp #PAINT_ROWS
    bcc few
    lda #PAINT_ROWS
few:
    sta f:PAINT_T + 2           ; how many rows
    lda f:PAINT_TY
    sta f:PAINT_T + 4
gathered:                       ; `paint_refresh` comes in here, with the
                                ; column, the rows and the first one set
    jsr paint_stage
    lda #PAINT_COLUMNS
    sta f:PAINT_M + 2
    lda f:PAINT_T
    jsr paint_mod8
    jsr paint_times_rows
    sta f:PAINT_T + 14          ; the column of slots' first one
    lda #PAINT_ROWS
    sta f:PAINT_M + 2
    lda f:PAINT_T + 4
    jsr paint_mod8
    sta f:PAINT_T + 4           ; y mod 30
    ; How many fit before the column of slots laps.
    lda #PAINT_ROWS
    sec
    sbc f:PAINT_T + 4
    cmp f:PAINT_T + 2
    bcc laps
    lda f:PAINT_T + 2
laps:
    sta f:PAINT_T + 6
    lda f:PAINT_T + 2
    sec
    sbc f:PAINT_T + 6
    sta f:PAINT_T + 2           ; and how many after
    lda f:PAINT_T + 14
    clc
    adc f:PAINT_T + 4
    jsr paint_slot_vram
    sta f:PAINT_T + 8
    lda f:PAINT_T + 6
    asl a
    asl a
    asl a
    asl a
    asl a
    sta f:PAINT_T + 6           ; in bytes
    jsr paint_enqueue
    lda f:PAINT_T + 2
    beq none
    ; The rest, from the column of slots' first one and where the first
    ; run ended in the cartridge.
    lda f:PAINT_T + 10
    clc
    adc f:PAINT_T + 6
    sta f:PAINT_T + 10
    lda f:PAINT_T + 14
    jsr paint_slot_vram
    sta f:PAINT_T + 8
    lda f:PAINT_T + 2
    asl a
    asl a
    asl a
    asl a
    asl a
    sta f:PAINT_T + 6
    jsr paint_enqueue
none:
    rts
.endproc

; Row A of the painting into its slots, from column `PAINT_T` to the one
; before `PAINT_T + 2` —the ones inside the map—, one DMA a tile. Into the
; queue at Y, past them. The row's `y mod 30` and the slot that walks live on
; the stack.
.proc paint_enqueue_row
.a16
.i16
    sta f:PAINT_T + 4           ; the row
    lda f:PAINT_ENT
    tax
    lda f:PAINT_T + 4
    cmp f:paint_table + PR_H, x
    bcc inside
    rts
inside:
    ; The columns, inside the map.
    lda f:PAINT_T + 2
    bpl ends_after
    rts                         ; all of them before the map
ends_after:
    cmp f:paint_table + PR_W, x
    bcc in_map
    lda f:paint_table + PR_W, x
in_map:
    sta f:PAINT_T + 2           ; where they end
    lda f:PAINT_T
    bpl from_it
    lda #0
from_it:
    sta f:PAINT_T               ; the first one
    cmp f:PAINT_T + 2
    bcc some
    rts
some:
    lda #PAINT_ROWS
    sta f:PAINT_M + 2
    lda f:PAINT_T + 4
    jsr paint_mod8
    pha                         ; 3, s: y mod 30
    lda #PAINT_COLUMNS
    sta f:PAINT_M + 2
    lda f:PAINT_T
    jsr paint_mod8
    sta f:PAINT_T + 14          ; x mod 33, which walks
    jsr paint_times_rows
    clc
    adc 1, s
    pha                         ; 1, s: the slot, which walks
    lda #32
    sta f:PAINT_T + 6
tile:
    lda 1, s
    jsr paint_slot_vram
    sta f:PAINT_T + 8
    lda f:PAINT_T
    jsr paint_numbers_at
    lda [cells_ptr]
    jsr paint_source_of         ; straight from the piece, as it always was
    jsr paint_enqueue
    ; The next column: its slot 30 further, or the first lap's.
    lda f:PAINT_T + 14
    inc a
    cmp #PAINT_COLUMNS
    bcc same_lap
    lda #0
    sta f:PAINT_T + 14
    lda 3, s
    sta 1, s
    bra next
same_lap:
    sta f:PAINT_T + 14
    lda 1, s
    clc
    adc #PAINT_ROWS
    sta 1, s
next:
    lda f:PAINT_T
    inc a
    sta f:PAINT_T
    cmp f:PAINT_T + 2
    bcc tile
    pla
    pla
none:
    rts
.endproc

; Where the screen starts, in cells: across, from what the PPU is given —the
; camera and the shake—, rounded down also when it is negative; down, the
; camera, which never is: the PPU shows line `scroll_y + 1`, which is it.
; Into `PAINT_T` and `PAINT_T + 2`.
.proc paint_screen_cells
.a16
.i16
    lda f:screen_x
    cmp #$8000
    ror a
    cmp #$8000
    ror a
    cmp #$8000
    ror a
    sta f:PAINT_T
    lda camera_y
    lsr a
    lsr a
    lsr a
    sta f:PAINT_T + 2
    rts
.endproc

; The queue to VRAM, with the data bank at 0. Sixteen bits.
.proc paint_flush_queue
.a16
.i16
    sep #$20
.a8
    lda #$80
    sta VMAIN
    lda #$01                    ; two registers, word by word
    sta DMAP0
    lda #$18
    sta BBAD0
    rep #$20
.a16
    ldx #0
dma:
    lda f:PAINT_Q, x
    sta VMADDL
    lda f:PAINT_Q + 2, x
    sta A1T0L
    lda f:PAINT_Q + 6, x
    sta DAS0L
    sep #$20
.a8
    lda f:PAINT_Q + 4, x
    sta A1B0
    lda #$01
    sta MDMAEN
    rep #$20
.a16
    txa
    clc
    adc #8
    tax
    cmp f:PAINT_QN
    bcc dma
    rts
.endproc

; One frame: what came into view, into the queue for `paint_flush`. After
; `follow_camera`, which set where the screen starts.
;
; **A column goes when it is needed**: it is one run of slots and of
; cartridge, two DMAs at most, and the one coming in goes over the one that
; just left. Two a frame at most; if the camera went further, the rest comes
; on the next frames.
;
; **A row goes ahead**: it is 33 DMAs, too many for the vblank of a frame
; that also takes a column. So the slots hold 30 rows and the screen shows
; 29: the spare one is on the side the camera last went, and when the camera
; crosses a row the next one is uploaded over the row that just left,
; `PAINT_STEP` tiles a frame —`PAINT_JOB` and `PAINT_JK`—, before it comes
; into view. If the camera gets there first, or turns back while the row
; that left is half overwritten, what is missing goes in that frame.
.proc paint_tick
.a8
.i16
    lda f:PAINT_ON
    bne on
    rtl
on:
    php
    rep #$30
.a16
    ; Last frame's not uploaded yet —a frame that lasted two—: the slots
    ; stay as they are, and the next one catches up.
    lda f:PAINT_QN
    beq free
    plp
    rtl
free:
    lda #0
    sta f:PAINT_SP              ; and so are the columns it gathered
    jsr paint_screen_cells
    lda f:PAINT_T
    pha                         ; where the screen starts across
    lda f:PAINT_T + 2
    pha                         ; and down
    ; Which way the camera went last, down.
    lda camera_y
    sec
    sbc f:PAINT_LASTY
    beq same_way
    sep #$20
.a8
    bmi went_up
    lda #0
    bra went
went_up:
    lda #1
went:
    sta f:PAINT_DIR
    rep #$20
.a16
same_way:
    lda camera_y
    sta f:PAINT_LASTY
    sep #$20
.a8
    lda #0
    sta f:PAINT_COST
    rep #$20
.a16
    ldy #0

    ; The columns first: a row ahead is uploaded for the columns the slots
    ; hold, and one that comes in starts it over. How many may come in is
    ; at 1, s, down at 3, s and across at 5, s.
    lda #2
    pha
column:
    lda 5, s
    sec
    sbc f:PAINT_TX
    beq columns_done
    bmi left
    lda f:PAINT_TX
    inc a
    sta f:PAINT_TX
    clc
    adc #(PAINT_COLUMNS - 1)
    bra one_column
left:
    lda f:PAINT_TX
    dec a
    sta f:PAINT_TX
one_column:
    jsr paint_enqueue_column
    lda #0
    sta f:PAINT_JK
    sep #$20
.a8
    lda f:PAINT_COST
    clc
    adc #2                      ; 960 bytes in two DMAs: two poses
    sta f:PAINT_COST
    rep #$20
.a16
    lda 1, s
    dec a
    sta 1, s
    bne column
columns_done:
    pla

    ; The row. Down is at 1, s.
    lda f:PAINT_JOB
    cmp #$FFFF
    bne a_job
    ; None going: the camera behind the slots —it moved more than a row in
    ; a frame— gets the row it needs now, and one that just crossed a row on
    ; the spare's side starts the next one.
    lda 1, s
    sec
    sbc f:PAINT_TY
    beq at_first
    bmi behind_up
    cmp #1
    beq one_down
    lda f:PAINT_TY
    clc
    adc #PAINT_ROWS
    bra behind
behind_up:
    lda f:PAINT_TY
    dec a
behind:
    sta f:PAINT_JOB
    lda #0
    sta f:PAINT_JK
    brl now
at_first:
    ; The spare row is below: going up, the one above the screen goes over
    ; it. Not past the map's top.
    lda f:PAINT_DIR
    and #$00FF
    beq no_row
    lda f:PAINT_TY
    beq no_row
    dec a
    bra start
one_down:
    ; The spare row is above: going down, the one below the screen goes over
    ; it. Not past the map's bottom.
    lda f:PAINT_DIR
    and #$00FF
    bne no_row
    lda f:PAINT_ENT
    tax
    lda f:PAINT_TY
    clc
    adc #PAINT_ROWS
    cmp f:paint_table + PR_H, x
    bcs no_row
start:
    sta f:PAINT_JOB
    lda #0
    sta f:PAINT_JK
    bra ahead
no_row:
    brl rows_done
a_job:
    ; One going: whether the camera got there first.
    sec
    sbc f:PAINT_TY
    cmp #PAINT_ROWS
    beq job_down
    cmp #$FFFF
    beq job_up
    brl now                     ; putting back a row that left: it is in view
job_down:
    ; The row below the screen over the first: needed when the screen
    ; reaches it, and the first, which it half overwrote, if the camera
    ; turned back to it.
    lda 1, s
    sec
    sbc f:PAINT_TY
    beq turned_down
    bmi turned_down
    cmp #2
    bcc ahead
    brl now
turned_down:
    lda f:PAINT_TY
    bra turned
job_up:
    ; The row above the screen over the last: the same, the other way.
    lda 1, s
    sec
    sbc f:PAINT_TY
    bmi now
    beq ahead
    lda f:PAINT_TY
    clc
    adc #(PAINT_ROWS - 1)
turned:
    sta f:PAINT_JOB             ; the one that left, back
    lda #0
    sta f:PAINT_JK
    bra now
ahead:
    lda #PAINT_COLUMNS
    sec
    sbc f:PAINT_JK
    cmp #PAINT_STEP
    bcc go
    lda #PAINT_STEP
    bra go
now:
    lda #PAINT_COLUMNS
    sec
    sbc f:PAINT_JK
go:
    ; A tiles of the row, from column `PAINT_JK` of the slots'.
    pha
    sep #$20
.a8
    clc
    adc #3
    lsr a
    lsr a                       ; a pose's time for every four DMAs of 32
                                ; bytes, rounded up: about six fit
    clc
    adc f:PAINT_COST
    sta f:PAINT_COST
    rep #$20
.a16
    lda f:PAINT_TX
    clc
    adc f:PAINT_JK
    sta f:PAINT_T
    clc
    adc 1, s
    sta f:PAINT_T + 2
    pla
    clc
    adc f:PAINT_JK
    sta f:PAINT_JK
    lda f:PAINT_JOB
    jsr paint_enqueue_row
    lda f:PAINT_JK
    cmp #PAINT_COLUMNS
    bcc rows_done
    ; The whole row is up: the slots hold one row further that way.
    lda f:PAINT_JOB
    sec
    sbc f:PAINT_TY
    cmp #PAINT_ROWS
    bne not_down
    lda f:PAINT_TY
    inc a
    sta f:PAINT_TY
    bra finished
not_down:
    cmp #$FFFF
    bne finished
    lda f:PAINT_TY
    dec a
    sta f:PAINT_TY
finished:
    lda #$FFFF
    sta f:PAINT_JOB
rows_done:
    pla
    pla
.ifdef paint_swaps
    jsr paint_refresh
.endif
    tya
    sta f:PAINT_QN
    plp
    rtl
.endproc

.ifdef paint_swaps
; What a swap changed, into the queue at Y, which it leaves past it: the
; stretches of the record's list from `PAINT_NEXT` on, around the list, the
; part of each the slots hold, until `PAINT_LEFT` is zero or this frame's
; share is spent: `PAINT_SHARE` less what the columns and the row took. One
; out of view, or the same in the painting before, costs a little too, so that
; a long list does not hold the tick.
; From `paint_tick`.
.proc paint_refresh
.a16
.i16
    lda f:PAINT_LEFT
    bne some
    rts
some:
    ; A line of a box going up is four poses by itself and looks at the clock:
    ; it goes first, and this waits. See `flush_video`.
    lda msg_upload
    and #$00FF
    beq no_line
    rts
no_line:
    ; The columns and the row took `PAINT_COST` poses.
    lda f:PAINT_COST
    and #$00FF
    cmp #(PAINT_SHARE / PAINT_POSE)
    bcc spare
    rts
spare:
    asl a
    asl a
    sta f:PAINT_SPARE
    asl a
    asl a
    clc
    adc f:PAINT_SPARE           ; times twenty
    eor #$FFFF
    sec
    adc #PAINT_SHARE
    sta f:PAINT_SPARE
    ; The rows the slots hold, but the one the row ahead is going over: what
    ; is there is the other's already.
    lda f:PAINT_TY
    sta f:PAINT_FROM
    clc
    adc #PAINT_ROWS
    sta f:PAINT_TO
    lda f:PAINT_JOB
    cmp #$FFFF
    beq change
    cmp f:PAINT_TO
    bne not_below
    lda f:PAINT_FROM
    inc a
    sta f:PAINT_FROM
    bra change
not_below:
    inc a
    cmp f:PAINT_TY
    bne change
    lda f:PAINT_TO
    dec a
    sta f:PAINT_TO
change:
    lda f:PAINT_ENT
    tax
    lda f:paint_table + PR_CHANGES, x
    clc
    adc f:PAINT_NEXT
    sta cells_ptr               ; the list never crosses a bank
    sep #$20
.a8
    lda f:paint_table + PR_CHANGES + 2, x
    sta cells_ptr + 2
    rep #$20
.a16
    phy
    ; Whether it changes between the painting before and this one: its classes,
    ; a byte a painting, after the list.
    lda f:PAINT_WAS
    cmp #$00FF
    beq changes
    pha
    ldy #6
    lda [cells_ptr], y
    sec
    sbc f:PAINT_NEXT            ; from `cells_ptr`, which is past the start
    sta f:PAINT_T + 6
    clc
    adc 1, s
    tay
    pla
    lda [cells_ptr], y
    and #$00FF
    sta f:PAINT_T + 8
    lda f:PANO_IMG
    and #$00FF
    clc
    adc f:PAINT_T + 6
    tay
    lda [cells_ptr], y
    and #$00FF
    cmp f:PAINT_T + 8
    bne changes
    brl unseen
changes:
    ldy #0
    lda [cells_ptr], y
    sta f:PAINT_T               ; the column
    sec
    sbc f:PAINT_TX
    cmp #PAINT_COLUMNS
    bcc a_column
    brl unseen                  ; before the slots' first is past them too
a_column:
    iny
    iny
    lda [cells_ptr], y          ; the first row
    pha
    iny
    iny
    clc
    adc [cells_ptr], y          ; and the one past the last
    cmp f:PAINT_TO
    bcc ends
    lda f:PAINT_TO
ends:
    sta f:PAINT_T + 2
    pla
    cmp f:PAINT_FROM
    bcs starts
    lda f:PAINT_FROM
starts:
    sta f:PAINT_T + 4
    lda f:PAINT_T + 2
    sec
    sbc f:PAINT_T + 4
    beq unseen
    bcc unseen
    sta f:PAINT_T + 2           ; how many
    ; Two DMAs if the column of slots laps in it, or one. Not the whole of it
    ; if it does not fit: the next frame's.
    clc
    adc #4
    sta f:PAINT_T + 6
    lda #PAINT_ROWS
    sta f:PAINT_M + 2
    lda f:PAINT_T + 4
    jsr paint_mod8
    clc
    adc f:PAINT_T + 2
    cmp #(PAINT_ROWS + 1)
    bcc one_run
    lda f:PAINT_T + 6
    adc #3                      ; and the carry
    sta f:PAINT_T + 6
one_run:
    lda f:PAINT_SPARE
    sec
    sbc f:PAINT_T + 6
    bcc full
    sta f:PAINT_SPARE
    ; And in `PAINT_COL`, beside this frame's columns.
    lda f:PAINT_T + 2
    asl a
    asl a
    asl a
    asl a
    asl a
    clc
    adc f:PAINT_SP
    cmp #(PAINT_COL_BYTES + 1)
    bcs full
    ply
    jsr paint_enqueue_column::gathered
    bra gone
unseen:
    ply
    lda f:PAINT_SPARE
    dec a
    sta f:PAINT_SPARE
gone:
    ; The next one, around the list.
    lda f:PAINT_ENT
    tax
    lda f:paint_table + PR_CHANGES_N, x
    asl a
    asl a
    asl a                       ; eight bytes each
    sta f:PAINT_T
    lda f:PAINT_NEXT
    clc
    adc #8
    cmp f:PAINT_T
    bcc in_list
    lda #0
in_list:
    sta f:PAINT_NEXT
    lda f:PAINT_LEFT
    dec a
    sta f:PAINT_LEFT
    beq spent
    lda f:PAINT_SPARE
    beq spent
    bmi spent
    brl change
full:
    ply
spent:
    ; What it took, in poses, rounded up.
    lda #(PAINT_SHARE + PAINT_POSE - 1)
    sec
    sbc f:PAINT_SPARE
    ldx #0
pose:
    cmp #PAINT_POSE
    bcc counted
    sbc #PAINT_POSE
    inx
    bra pose
counted:
    txa
    sep #$20
.a8
    sta f:PAINT_COST            ; the columns' and the row's is in it
    rep #$20
.a16
    rts
.endproc
.endif

; The queue, in the vblank: from `flush_video`, before the poses, which get
; what is left of the budget. It goes before them because a slot that is
; late shows the cell that left, at the screen's edge, and a pose that is
; late shows the one before.
.proc paint_flush
.a8
.i16
    lda f:PAINT_ON
    bne on
    rtl
on:
    php
    phb
    pea $0000
    plb
    plb
    rep #$30
.a16
    lda f:PAINT_QN
    beq done
    jsr paint_flush_queue
    lda #0
    sta f:PAINT_QN
    sep #$20
.a8
    lda vq_cap
    sec
    sbc f:PAINT_COST
    bcs fits
    lda #0
fits:
    sta vq_cap
done:
    plb
    plp
    rtl
.endproc

; All the slots, with the screen off: the 33 columns from where the screen
; starts, and the blank tile. From `load_above` —every load and every return
; from a screen, which overwrite them— and from `fill_window` —every jump of
; the camera—.
.proc paint_load
.a8
.i16
    lda f:PAINT_ON
    bne on
    rtl
on:
    php
    phb
    pea $0000
    plb
    plb
    rep #$30
.a16
    jsr paint_screen_cells
    lda f:PAINT_T
    sta f:PAINT_TX
    lda f:PAINT_T + 2
    sta f:PAINT_TY              ; the spare row below
    lda #$FFFF
    sta f:PAINT_JOB
    lda camera_y
    sta f:PAINT_LASTY
    sep #$20
.a8
    lda #0
    sta f:PAINT_DIR
    rep #$20
.a16
.ifdef paint_swaps
    lda #0
    sta f:PAINT_LEFT            ; every slot goes up from the painting shown
.endif
    ; The blank tile, from `zero`.
    lda #(PAINT_COLUMNS * PAINT_ROWS)
    jsr paint_slot_vram
    sta VMADDL
    lda #.loword(zero)
    sta A1T0L
    lda #32
    sta DAS0L
    sep #$20
.a8
    lda #^zero
    sta A1B0
    lda #$80
    sta VMAIN
    lda #$09                    ; two registers, fixed source
    sta DMAP0
    lda #$18
    sta BBAD0
    lda #$01
    sta MDMAEN
    rep #$20
.a16
    lda f:PAINT_TX
    pha                         ; 3, s: the column
    lda #PAINT_COLUMNS
    pha                         ; 1, s: how many are left
column:
    lda #0
    sta f:PAINT_SP
    ldy #0
    lda 3, s
    jsr paint_enqueue_column
    tya
    beq outside
    sta f:PAINT_QN
    jsr paint_flush_queue
outside:
    lda 3, s
    inc a
    sta 3, s
    lda 1, s
    dec a
    sta 1, s
    bne column
    pla
    pla
    lda #0
    sta f:PAINT_QN
    plb
    plp
    rtl
.endproc

.endif
