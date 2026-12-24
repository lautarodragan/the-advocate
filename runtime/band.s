; --- The band: a picture too wide for the objects, in BG2 ---------------------
;
; The console draws 34 slivers —8-pixel columns of objects— on a line, and a
; place title as wide as the screen takes nearly all of them: the characters
; on its lines lose theirs. So the converter sends such a picture, when it
; can, to **a band of BG2**: on the lines it covers, HDMA points BG2 at rows
; 20 and up of the message window's tilemap, past the message's two planes
; —as `ShowWindow` does, show_window.s—, and those rows carry the picture's
; cells. The objects are not touched, and the characters keep the line. See
; `band` in the converter's pictures.rs for which pictures, and the decision
; in the book, "A picture too wide for the objects is a band of BG2".
;
; **The cells are the map's sprite tiles**: the converter cut the picture on
; the screen's 8-pixel grid into 8x8 cells of the map's sprite bank, as it
; cuts a sparse one, and its entry's objects are those cells, each the
; screen's column and row and the word BG2 shows there —a sprite tile
; reached past BG2's base, which wraps at 32K words; its palette and the
; priority of the layer above—. Nothing goes up when it is shown but its
; tilemap rows and its colours.
;
; **The layer above stays beside the picture with the camera at rest**: the
; band's rows are the layer's own rows, read from VRAM, with the inked cells
; put over them, as ShowWindow does. Both tilemaps name tiles from BG2's
; base, so an entry is the same in either. With the camera off the 8-pixel
; grid, or moving, the rows are the inked cells alone: the layer above is
; lost on the band's lines until the camera rests again.
;
; **Its colours go in a background palette while it shows**: one the map
; leaves free, or palette 0, the window's, which the converter takes only
; when the window leaves it all fifteen entries. They are written in every
; vblank it shows —the screen's tint uploads the map's palettes from the
; shadow, and a free one there is whatever the shadow has—, and palette 0
; gets the System's colours back when it goes.
;
; **A message's window and the band share the screen when they can**: a
; band whose lines are all above or all below the window's stays up, and
; `msg_hdma_build` cuts the map's stretch around it —`band_run`—, if its
; palette is its own, or if it is 0, the window's, and fifteen lines part
; the two, where channel 5 swaps the colours —"palette 0 beside a window",
; below—. Never in palette 1, which a face writes on the window's lines.
; Otherwise the message wins: the band goes while it is being
; composed or is up, and comes back when it closes. A choice and a big
; picture always win. Vampires Dawn's place titles fade in under the box of
; whoever is talking, from a parallel event: with the message winning they
; never showed.
;
; **The rows are made one at a time**, in `BAND_BUF`, and go up one per
; vblank: `text_buf` is the message's while a line is typed. Made again
; while the band shows —the camera started or stopped—, its rows change one
; by one over a few frames.
;
; **The transparency is a cut**: shown from the objects' half step down,
; `PIC_HIDDEN`; hidden above it. A first version: the choice is taro's, in
; the task `a-picture-too-wide-for-the-objects-shows-as-a-band-of-bg2`.
;
; One band at a time: the last picture shown with one takes it. The hooks
; are `band_take` in `pic_show`, `band_clear` in `pic_clear`, `band_tick` in
; `pic_tick`, `band_vblank` in `flush_video` when no message is up and
; `band_with_window` when one is, `band_off` there when one appears,
; `band_msg_start` and `band_run` in `msg_hdma_build`, and `band_lost` in
; `stamp_window_at`.

.ifdef BAND_PICTURES

; The entry's palette byte: the picture is a band. `PICTURE_BAND` in
; rm2k-snes-mapdata.
PIC_BAND = $20

BAND_PLANE_ROW = 20             ; the first row of the window's tilemap past
                                ; the message's two planes
BAND_ROWS_MAX  = 32 - BAND_PLANE_ROW

; `BAND_PHASE`: what the main loop and the vblank pass each other. The tick
; acts only in IDLE and READ_DONE, the vblank only in READ, PUT and HIDE.
BP_IDLE      = 0
BP_READ      = 1                ; the vblank reads the layer's row
BP_READ_DONE = 2                ; the tick puts the cells over it
BP_PUT       = 3                ; the vblank puts the row up
BP_HIDE      = 4                ; the vblank takes the band off
BP_MAKE      = 5                ; the tick makes the row of the cells alone

; `BAND_KIND`: what the rows on the screen carry.
BK_NONE  = 0
BK_CELLS = 1                    ; the cells alone
BK_LAYER = 2                    ; over the layer above, at `BAND_CAM`

; The last line a vblank step may start on: a row read is two DMAs of up to
; 64 bytes and their setup, a row put one, each under two lines. Before
; `VBLANK_WRITES_END`.
BAND_ROW_LATEST = VBLANK_WRITES_END - 2

; The lines channel 5 takes to put fifteen colours in, one a line, between a
; band in palette 0 and a window; and the bytes of one.
SHARE_GAP   = 15
SHARE_GROUP = 4

.pushseg
.segment "FARBSS"
BAND_SLOT:   .res 1             ; the slot whose picture it is, + 1; 0 none
BAND_CELLS:  .res 2             ; its cells in `picture_data`
BAND_COUNT:  .res 1             ; how many
BAND_COLORS: .res 2             ; its colours in `picture_data`, entry 0's
BAND_PAL:    .res 1             ; the background palette they go in
BAND_TOP:    .res 1             ; the screen's first row it takes
BAND_ROWS:   .res 1             ; and how many
BAND_PHASE:  .res 1
BAND_KIND:   .res 1             ; what the rows up carry; BK_NONE: off
BAND_WANT:   .res 1             ; what the rows being made will carry
BAND_CAM:    .res 2             ; the camera last frame, as one word
BAND_RROW:   .res 1             ; the row being made
BAND_BUF:    .res 64            ; and the row: 32 tilemap words
BAND_OWN:    .res 1             ; its own tables are in `hdma_sc`
BAND_MSG:    .res 1             ; the window's carry it; $FF: made again
BAND_MOK:    .res 1             ; the window's being built carry it
BAND_AT:     .res 1             ; the line they are built down to
BAND_T:      .res 2             ; scratch
BAND_U:      .res 2
BAND_V:      .res 2
LEND_SLOT:   .res 1             ; the picture slot whose band borrows, + 1; 0 none
LEND_K:      .res 1             ; how many of the cache's slots it borrows
LEND_SENT:   .res 1             ; how many of them are in the queue already
LEND_PHASE:  .res 1             ; LP_*
LEND_SRC:    .res 3             ; its tiles: `picture_lent`'s blob
SHARE_OK:    .res 1             ; `SHARE_SYS` and `SHARE_BAND` are this band's
SHARE_CH5:   .res 1             ; channel 5's bit while the band has it, or 0
SHARE_KEY:   .res 1             ; what `SHARE_TABLE` was built for; $FF none
SHARE_W:     .res 1             ; scratch, in the vblank: the window's first line
SHARE_AT:    .res 1             ; and the line the table has reached
; Channel 5's lines, four bytes each —CGADD twice, then the colour—: the
; window's fifteen, then the band's. See "palette 0 beside a window".
SHARE_SYS:   .res SHARE_GAP * SHARE_GROUP
SHARE_BAND:  .res SHARE_GAP * SHARE_GROUP
SHARE_TABLE: .res 32            ; its entries: see `share_table`
.popseg
.assert SHARE_BAND = SHARE_SYS + SHARE_GAP * SHARE_GROUP, lderror, "the band's lines go after the window's"
.assert ^SHARE_SYS = ^MSG_FACE_DATA && ^SHARE_BAND = ^MSG_FACE_DATA && ^(SHARE_BAND + SHARE_GAP * SHARE_GROUP - 1) = ^MSG_FACE_DATA, lderror, "channel 5's lines and the face's share its one bank byte"

; `LEND_PHASE`: how far the lent slots' tiles are.
LP_SEND  = 1                    ; into `vram_drain`'s queue, a few a frame
LP_DRAIN = 2                    ; queued: up when the queue has gone
LP_READY = 3                    ; up: the band may show

; How many lent slots go into the queue in one frame: with the hero's, which
; goes in front, no more than `VQ_PER_FRAME`, so all of them go up in the
; next vblank. And the bytes of each, a pose of the queue: its mask and its
; sixteen tiles.
LEND_BATCH = VQ_PER_FRAME - 1
LEND_POSE  = 2 + 16 * 32

.pushseg
.segment "LOOSE_band"
.a8
.i16

; From `pic_show`, with the slot in X and its entry's palette byte in A:
; a picture with a band takes it. Keeps X.
.proc band_take
.a8
.i16
    and #PIC_BAND
    bne band
    ; Another picture in the slot of the band's: the band goes.
    txa
    inc a
    cmp f:BAND_SLOT
    bne done
    lda #0
    sta f:BAND_SLOT
done:
    rtl
band:
    phx
    txa
    inc a
    sta f:BAND_SLOT
    lda f:PIC_IMG, x
    jsr pic_entry_far
    lda f:picture_data + 4, x
    sta f:BAND_COUNT
    lda f:picture_data + 5, x
    and #$07
    sta f:BAND_PAL
    lda f:picture_data + 12, x
    sta f:BAND_TOP
    lda f:picture_data + 13, x
    sta f:BAND_ROWS
    rep #$20
.a16
    lda f:picture_data + 6, x
    sta f:BAND_CELLS
    lda f:picture_data + 8, x
    sta f:BAND_COLORS
    sep #$20
.a8
    ; One whose tiles the bank has no room for borrows the cache's slots:
    ; see "lent slots", below.
    lda f:picture_data + 14, x
    beq own_tiles
    jsr lend_take
own_tiles:
    ; Whatever is up is another picture's: made again, and the tables with
    ; it.
    lda #0
    sta f:BAND_OWN
    sta f:SHARE_OK              ; its colours for channel 5, composed again
    lda #$FF
    sta f:BAND_MSG
    sta f:SHARE_KEY
    lda #BK_NONE
    sta f:BAND_WANT
    lda f:BAND_KIND
    beq off
    lda #BK_CELLS               ; up, but stale: not the layer's
    sta f:BAND_KIND
    lda #$FF
    sta f:BAND_CAM              ; and not at rest
off:
    plx
    rtl
.endproc

; `pic_entry`, from this bank: the entry of picture A8 in X.
.proc pic_entry_far
.a8
    jsl f:pic_entry_l
    rts
.endproc

; From `pic_clear`: no band, on a map's load or a reset. The load turns the
; HDMA off and writes the window's palette again.
.proc band_clear
.a8
.i16
    lda #0
    sta f:BAND_SLOT
    sta f:BAND_PHASE
    sta f:BAND_KIND
    sta f:BAND_OWN
    sta f:BAND_MSG
    sta f:LEND_SLOT
    sta f:LEND_PHASE
    sta f:SHARE_OK
    sta f:SHARE_CH5
    lda #$FF
    sta f:SHARE_KEY
    rtl
.endproc

; --- lent slots ------------------------------------------------------------------
;
; **A band whose tiles the sprite bank has no room for borrows the cache's
; last slots while it shows**: the converter cut its tiles into those
; slots' 4x4s —`pictures::lend`—, its entry says how many in byte 14 and
; which of `picture_lent`'s blobs they are in byte 15, and nothing of it is
; in the map's bank. Shown, the cache counts that many fewer
; —`cache_lend`—, its tiles go up into them through `vram_drain`'s queue,
; as poses do, and the band shows once they are up. The furthest from the
; hero wait for a slot meanwhile; when the picture is erased the cache has
; them back —`cache_unlend`—. Vampires Dawn's place titles fade in on
; arrival and out a few seconds later, on maps whose cache fills the bank
; (taro's (b), 2026-12-08, in the task
; `a-title-the-vram-cannot-hold-is-not-drawn`).
;
; One title at a time borrows: another that borrows gives the first's slots
; back first. Anything that reloads the bank —a battle, the menu, a big
; picture— loads the cache whole again, and `lend_reload` borrows anew and
; sends the tiles again.

; From `band_take`, with the entry in X and its byte 14 in A: the slots
; borrowed and the tiles on their way.
.proc lend_take
.a8
.i16
    pha                         ; how many
    lda f:picture_data + 15, x  ; whose tiles
    pha
    jsr lend_return             ; one borrowing before gives them back
    pla
    rep #$20
.a16
    and #$00FF
    sta f:BAND_T
    asl a
    clc
    adc f:BAND_T                ; three bytes each
    tax
    lda f:picture_lent, x
    sta f:LEND_SRC
    sep #$20
.a8
    lda f:picture_lent + 2, x
    sta f:LEND_SRC + 2
    pla
    sta f:LEND_K
    jsr cache_lend
    lda f:BAND_SLOT
    sta f:LEND_SLOT
    lda #0
    sta f:LEND_SENT
    lda #LP_SEND
    sta f:LEND_PHASE
    rts
.endproc

; The slots back to the cache, if a band borrows them. X is lost.
.proc lend_return
.a8
.i16
    lda f:LEND_SLOT
    beq none
    lda #0
    sta f:LEND_SLOT
    sta f:LEND_PHASE
    jsr cache_unlend
none:
    rts
.endproc

; From `load_sprite`, after `cache_load` made the cache whole: a band that
; borrows borrows again, and its tiles go up again. X is lost.
.proc lend_reload
.a8
.i16
    lda f:LEND_SLOT
    beq none
    lda f:LEND_K
    jsr cache_lend
    lda #0
    sta f:LEND_SENT
    lda #LP_SEND
    sta f:LEND_PHASE
none:
    rtl
.endproc

; Every frame, from `band_tick`: the picture that borrows still up, or the
; slots back; and its tiles a few slots a frame into the queue, only when
; the queue is empty so that they go up in the next vblank, and then up
; once it has emptied again.
.proc lend_tick
.a8
.i16
    lda f:LEND_SLOT
    bne lent
    rts
lent:
    dec a
    rep #$20
.a16
    and #$00FF
    tax
    sep #$20
.a8
    lda f:PIC_IMG, x
    cmp #PIC_NONE
    beq back
    jsr pic_entry_far
    lda f:picture_data + 14, x
    bne still                   ; another picture in its slot borrows none
back:
    jmp lend_return
still:
    lda f:LEND_PHASE
    cmp #LP_SEND
    beq send
    cmp #LP_DRAIN
    bne done
    lda f:vq_n
    bne done
    lda #LP_READY
    sta f:LEND_PHASE
done:
    rts
send:
    lda f:vq_n
    bne done                    ; behind nobody
    ldy #LEND_BATCH
one:
    lda f:LEND_SENT
    cmp f:LEND_K
    beq all
    ; The lent slots are the ones past the count: the slot is the count
    ; plus how many went already.
    clc
    adc f:CACHE_N
    phy
    jsr cache_slot_vram         ; `vq_dest`
    ; Its tiles: the blob's pose number `LEND_SENT`.
    lda f:LEND_SENT
    rep #$20
.a16
    and #$00FF
    tax
    lda #0
    cpx #0
    beq added
add:
    clc
    adc #LEND_POSE
    dex
    bne add
added:
    clc
    adc f:LEND_SRC
    sta f:vq_src
    sep #$20
.a8
    lda f:LEND_SRC + 2
    sta f:vq_src + 2
    jsr lend_queue
    lda f:LEND_SENT
    inc a
    sta f:LEND_SENT
    ply
    dey
    bne one
    rts
all:
    lda #LP_DRAIN
    sta f:LEND_PHASE
    rts
.endproc

; The cache counts the last A slots fewer, so no row asks for them, and
; whatever they held is nobody's: a row whose slot it was finds its key gone
; and asks again —`cache_want`, in cache_slots.s—, waiting if the cache is
; full. Who waited and what was reserved is forgotten. The old looks
; `cache_was_note` kept are not: they are found by key among the slots
; under the count, so a lent one is never found. Here and not in
; cache_slots.s, whose bank is the cartridge's tightest.
.proc cache_lend
.a8
.i16
    sta f:BAND_T                ; how many
    lda f:CACHE_N
    sec
    sbc f:BAND_T
    sta f:CACHE_N
    rep #$20
.a16
    and #$00FF
    tax                         ; the first lent
    lda f:BAND_T
    and #$00FF
    tay
    sep #$20
.a8
    lda #$FF
nobody:
    sta f:CACHE_KEY, x
    sta f:CACHE_AGE, x
    inx
    dey
    bne nobody
    jsl f:cache_waits_forget
    rts
.endproc

; And back, all of them: the count the map's cache has. What the title left
; in them is nobody's key, so the first rows that ask take them.
.proc cache_unlend
.a8
.i16
    lda f:SHARE_N
    bpl none                    ; the map has no cache: a new map's load
    rep #$20
.a16
    lda f:CACHE_REC
    tax
    sep #$20
.a8
    lda f:cache_data, x         ; how many slots
    sta f:CACHE_N
    jsl f:cache_waits_forget
none:
    rts
.endproc

; The VRAM word of slot A's first tile, in `vq_dest`: `cache_tile`'s, in
; cache_slots.s, times sixteen words from the sprites' base.
.proc cache_slot_vram
.a8
.i16
    rep #$20
.a16
    and #$00FF
    asl a
    clc
    adc f:CACHE_REC
    tax
    lda f:cache_data + 3, x
    asl a
    asl a
    asl a
    asl a
    ldx map_ofs
    clc
    adc f:map_table + M_VRAM_SPRITE, x
    sta f:vq_dest
    sep #$20
.a8
    rts
.endproc

; `vq_src` and `vq_dest` at the end of `vram_drain`'s queue, as
; `vram_queue` puts a pose, which is in bank 0. Only with room for it: the
; caller sends no more than `LEND_BATCH` into an empty queue.
.proc lend_queue
.a8
.i16
    lda f:vq_n
    sta f:BAND_T
    asl a
    asl a
    clc
    adc f:BAND_T                ; times five
    rep #$20
.a16
    and #$00FF
    tax
    sep #$20
.a8
    lda f:vq_src
    sta f:vq + 0, x
    lda f:vq_src + 1
    sta f:vq + 1, x
    lda f:vq_src + 2
    sta f:vq + 2, x
    lda f:vq_dest
    sta f:vq + 3, x
    lda f:vq_dest + 1
    sta f:vq + 4, x
    lda f:vq_n
    inc a
    sta f:vq_n
    rts
.endproc

; From `stamp_window_at`: the window's tilemap and palette are the ROM's
; again —a map's load, a battle, a big picture, a System—: what was up is
; gone, and made again if it still shows. Keeps X and Y.
.proc band_lost
.a8
.i16
    php
    sep #$20
.a8
    lda #BK_NONE
    sta f:BAND_KIND
    lda #BP_IDLE
    sta f:BAND_PHASE
    lda #0
    sta f:SHARE_OK              ; a System's colours are others
    lda #$FF
    sta f:SHARE_KEY
    plp
    rtl
.endproc

; Whether the band shows this frame: its slot's picture up, with a band,
; under `PIC_HIDDEN`, and nothing that wins over it —a choice, a big
; picture, or a message whose window it cannot share, `band_beside`—. The
; carry set if it does. A8.
.proc band_wanted
.a8
.i16
    lda f:BAND_SLOT
    beq no
    cmp f:LEND_SLOT
    bne own
    lda f:LEND_PHASE
    cmp #LP_READY
    bne no                      ; its tiles are not up yet
    lda f:BAND_SLOT
own:
    dec a
    rep #$20
.a16
    and #$00FF
    tax
    sep #$20
.a8
    lda f:PIC_IMG, x
    cmp #PIC_NONE
    beq gone
    lda f:PIC_PAL, x
    and #PIC_BAND
    beq gone
    lda f:PIC_TRANS, x
    cmp #PIC_HIDDEN
    bcs no
    lda pick_active
    bne no
    lda f:BIG_FLAGS
    lsr a                       ; BIG_ON
    bcs no
    lda msg_state
    ora msg_open
    beq yes
    jsr band_beside
    bcc no
yes:
    sec
    rts
gone:
    lda #0
    sta f:BAND_SLOT
no:
    clc
    rts
.endproc

; The carry set if the band can stay with a message's window up: its lines
; all above or all below the window's eighty, and its palette not 1, which
; a face's HDMA writes on the window's lines. One of its own, 2 or over,
; needs nothing more. Palette 0, the window's, needs `SHARE_GAP` lines
; between the two, where channel 5 writes the colours of the one below
; —see "palette 0 beside a window", below—, and `share_fits`. A8; keeps X
; and Y.
.proc band_beside
.a8
.i16
    lda f:BAND_PAL
    beq shared
    cmp #2
    bcc no
    lda #0                      ; the lines between: none
    bra lines
shared:
    jsr share_fits
    bcc no
    lda #SHARE_GAP
lines:
    phx
    pha                         ; the lines it needs between
    lda f:MSG_PLACE
    and #MSG_WHERE
    rep #$20
.a16
    and #$00FF
    asl a
    asl a                       ; four bytes per position
    tax
    sep #$20
.a8
    lda f:BAND_TOP
    clc
    adc f:BAND_ROWS
    asl a
    asl a
    asl a                       ; the line past the band
    clc
    adc 1, s
    cmp f:place_rows + 0, x     ; where the window starts
    bcc beside
    beq beside
    lda f:place_rows + 0, x
    clc
    adc #(TEXT_WINDOW_ROWS * 8)
    clc
    adc 1, s
    sta f:BAND_T                ; the line past the window, and the gap
    lda f:BAND_TOP
    asl a
    asl a
    asl a
    cmp f:BAND_T
    bcs beside
    pla
    plx
no:
    clc
    rts
beside:
    pla
    plx
    sec
    rts
.endproc

; The camera as one word, to tell whether it moved: ShowWindow's. A16 out.
.proc band_camera
.a8
    rep #$20
.a16
    lda scroll_y
    inc a
    xba
    eor f:screen_x
    rts
.endproc

; The carry set if the camera is at rest on the 8-pixel grid: the screen's
; cells are then the layer's, as they were last frame. A8.
.proc band_at_rest
.a8
    lda f:screen_x
    and #7
    bne moving
    lda scroll_y
    inc a
    and #7
    bne moving
    jsr band_camera
.a16
    cmp f:BAND_CAM
    sep #$20
.a8
    bne moving
    sec
    rts
moving:
    clc
    rts
.endproc

; Every frame, from `pic_tick`: what the band's rows have to carry, and the
; row in `BAND_BUF` made —read by the vblank and the cells put over it, or
; the cells alone—. A8.
.proc band_tick
.a8
.i16
    phx
    phy
    jsr lend_tick
    jsr share_compose           ; palette 0's lines beside a window
    jsr band_wanted
    bcs wanted
    ; Off: the vblank takes it off, if it is up and nothing else is under
    ; way —a read or a put it finds unwanted, it drops—.
    lda f:BAND_PHASE
    cmp #BP_READ_DONE
    beq drop
    cmp #BP_MAKE
    bne not_ours
drop:
    lda #BP_IDLE
    sta f:BAND_PHASE
not_ours:
    lda f:BAND_PHASE
    bne camera
    lda f:BAND_KIND
    beq camera
    lda #BP_HIDE
    sta f:BAND_PHASE
    bra camera
wanted:
    lda f:BAND_PHASE
    cmp #BP_READ_DONE
    beq read
    cmp #BP_MAKE
    beq make
    cmp #BP_IDLE
    bne camera                  ; the vblank's turn
    ; What the rows have to carry: the layer at rest, the cells alone
    ; otherwise.
    jsr band_at_rest
    lda #BK_CELLS
    bcc kind
    lda #BK_LAYER
kind:
    cmp f:BAND_KIND
    beq camera                  ; up already
    sta f:BAND_WANT
    lda #0
    sta f:BAND_RROW
    lda f:BAND_WANT
    cmp #BK_LAYER
    beq to_read
make:
    jsr band_blank
    jsr band_overlay
    lda #BP_PUT
    sta f:BAND_PHASE
    bra camera
to_read:
    lda #BP_READ
    sta f:BAND_PHASE
    bra camera
read:
    ; The layer's row is in: still at rest where it was read, the cells
    ; over it; moved since, it says nothing, and the rows are made again.
    jsr band_at_rest
    bcs still
    lda #BP_IDLE
    sta f:BAND_PHASE
    bra camera
still:
    jsr band_overlay
    lda #BP_PUT
    sta f:BAND_PHASE
camera:
    jsr band_camera
.a16
    sta f:BAND_CAM
    sep #$20
.a8
    ply
    plx
    rtl
.endproc

; `BAND_BUF` with nothing: 32 words, word 0 the empty cell, as
; ShowWindow's. A8.
.proc band_blank
.a8
    rep #$20
.a16
    ldx #64
    lda #0
clear:
    dex
    dex
    sta f:BAND_BUF, x
    bne clear                   ; the flags are `dex`'s
    sep #$20
.a8
    rts
.endproc

; The picture's cells on the row `BAND_RROW` over `BAND_BUF`: each cell is
; its column, its row on the screen and its word. A8.
.proc band_overlay
.a8
    lda f:BAND_TOP
    clc
    adc f:BAND_RROW
    sta f:BAND_U                ; the screen's row being made
    lda f:BAND_COUNT
    sta f:BAND_T
    rep #$20
.a16
    lda f:BAND_CELLS
    tay
    sep #$20
.a8
cell:
    lda f:BAND_T
    beq done
    dec a
    sta f:BAND_T
    tyx
    lda f:picture_data + 1, x   ; the row
    cmp f:BAND_U
    bne next
    rep #$20
.a16
    lda f:picture_data, x       ; the column
    and #$001F
    asl a
    pha                         ; where it goes in `BAND_BUF`
    lda f:picture_data + 2, x   ; the word
    plx
    sta f:BAND_BUF, x
    sep #$20
.a8
next:
    iny
    iny
    iny
    iny
    bra cell
done:
    rts
.endproc

; In the vblank, from `flush_video` when no message is up: the band's row
; read, put up, or the band taken off, and its HDMA. The carry set when it
; is on the screen: `flush_video` has nothing more to do for the window.
; Keeps X and Y.
.proc band_vblank
.a8
.i16
    phx
    phy
    ; Something that wins over it: off now, whatever was under way.
    lda pick_active
    bne lose
    lda f:BIG_FLAGS
    lsr a                       ; BIG_ON
    bcs lose
    lda msg_state               ; a message being composed, if the window
    beq phases                  ; it will open leaves the band its lines
    jsr band_beside
    bcs phases
lose:
    jsr band_hide
    lda #BP_IDLE
    sta f:BAND_PHASE
    bra off
phases:
    jsr band_phase
    lda f:BAND_KIND
    beq off
    ; On the screen: its colours —the tint may have written over a free
    ; palette—, its tables if a message's are there, the camera for the
    ; map's stretches, and the channels on while the vblank lasts. In
    ; palette 0, channel 5 too, writing them above it and the window's
    ; below, for a window that opens: "palette 0 beside a window".
    jsr band_colours
    jsr share_fits
    bcc alone
    jsr share_vblank
    bra shared
alone:
    jsr share_off
shared:
    bit HVBJOY
    bpl tables_done             ; past the vblank: next one
    lda f:BAND_OWN
    bne tables_done
    jsr band_tables
    lda #1
    sta f:BAND_OWN
tables_done:
    rep #$20
.a16
    lda f:screen_x
    sta hdma_ofs_map
    lda scroll_y
    sta hdma_ofs_map + 2
    sep #$20
.a8
    jsl f:pano_hdma
    lda f:BIG_FLAGS
    and #BIG_WAVE_ON
    ora #HDMA_WINDOW
    ora f:PANO_HDMA
    ora f:SHARE_CH5
    jsl f:hdma_on               ; if the vblank has room left for it: vblank.s
    ply
    plx
    sec
    rtl
off:
    jsr share_off               ; `flush_video` turns the channel off
    ply
    plx
    clc
    rtl
.endproc

; In the vblank, from `flush_video` while a message's window is up, after
; it set the camera: the band's row read or put, or the band taken off if
; it cannot share the window's lines, its colours, and the window's tables
; built again when the band came or went since they were. Keeps X and Y.
.proc band_with_window
.a8
.i16
    php
    phx
    phy
    sep #$20
.a8
    lda pick_active
    bne lose
    jsr band_beside
    bcs phases
lose:
    jsr band_hide
    lda #BP_IDLE
    sta f:BAND_PHASE
    bra unshared
phases:
    jsr band_phase
    lda f:BAND_KIND
    beq unshared
    lda f:BAND_PAL
    bne own
    ; The window's palette: channel 5 parts them. Turned on only now, the
    ; channel waits for the next vblank's `HDMAEN`, which this one may not
    ; reach, and the window's tables carry the band from that one.
    lda f:SHARE_CH5
    pha
    jsr share_vblank
    pla
    ; goombario: pull-branch: the pulled `SHARE_CH5`, whether the channel was on before
    bne tables
    bra done
own:
    jsr band_colours
unshared:
    jsr share_off
tables:
    jsr band_msg_due
done:
    ply
    plx
    plp
    rtl
.endproc

; From `flush_video`, first thing with a window up, before the window's
; own steps: a band that is leaving taken off —palette 0 the window's
; again, channel 5 given back— and the tables built again if the band came
; or went since they were. `band_with_window` does both after its step,
; for a band that comes or goes in it; but it runs after the arrow and the
; box's typing, and a vblank that every frame reaches it past its end
; never builds the tables, and writes the colours where the PPU does not
; take them: the band erased with a box up stayed on the screen, its ink
; on the box's text, for good —the storm with its vblank filled to line 260, on
; bsnes (2026-12-15, task
; `the-storm-s-banner-stays-on-screen-after-it-is-erased-at-stall-260-on-bsnes`
; in the tasks repository)—. Asked here, it is where a window's opening
; asks for its own. Keeps X and Y.
.proc band_msg_tables
.a8
.i16
    php
    phx
    phy
    sep #$20
.a8
    lda f:BAND_PHASE
    cmp #BP_HIDE
    bne due
    jsr band_hide
    lda #BP_IDLE
    sta f:BAND_PHASE
    jsr share_off
due:
    jsr band_msg_due
    ply
    plx
    plp
    rtl
.endproc

; Whether the window's tables carry the band —`band_run` says so in
; `BAND_MSG` as they are built— and, if that is not what is up, built
; again: only while the vblank lasts, or the next one does it. A8.
.proc band_msg_due
.a8
.i16
    lda f:BAND_KIND
    beq want
    lda #1
want:
    cmp f:BAND_MSG
    beq done
    bit HVBJOY
    bpl done                    ; past the vblank: next one
    jsl f:msg_hdma_build
done:
    rts
.endproc

; The vblank's step: a row read, a row put, or the band off. A8.
.proc band_phase
.a8
.i16
    lda f:BAND_PHASE
    cmp #BP_READ
    bne not_read
    jmp band_read
not_read:
    cmp #BP_PUT
    bne not_put
    jmp band_put
not_put:
    cmp #BP_HIDE
    bne done
    jsr band_hide
    lda #BP_IDLE
    sta f:BAND_PHASE
done:
    rts
.endproc

; From `flush_video`, in the vblank in which a message's window appears:
; the band off, its palette the window's again, unless it can share the
; screen with the window. Sharing palette 0, the table gets the window's
; face here, before `msg_hdma_build` makes the window show: past it, this
; vblank may run out —"palette 0 beside a window"—. Keeps X and Y.
.proc band_off
.a8
.i16
    php
    phx
    phy
    sep #$20
.a8
    jsr band_beside
    bcc hide
    lda f:BAND_KIND
    beq done
    lda f:BAND_PAL
    bne done
    ; Channel 5 has to be on already, from `band_vblank`: turned on in
    ; this vblank, it may miss `HDMAEN` and the window would show in the
    ; band's colours. Then the window wins, this once.
    lda f:SHARE_CH5
    beq hide
    jsr share_vblank
    bra done
hide:
    jsr band_hide
    lda #BP_IDLE
    sta f:BAND_PHASE
done:
    ply
    plx
    plp
    rtl
.endproc

; Off the screen: `flush_video` turns the HDMA off, and palette 0 gets the
; window's colours back if the band had it. A8.
.proc band_hide
.a8
    lda f:BAND_KIND
    beq hidden
    lda #BK_NONE
    sta f:BAND_KIND
    lda f:BAND_PAL
    bne hidden                  ; a free one: nobody else's
    jsr band_window_colours
hidden:
    rts
.endproc

; The window's fifteen colours into palette 0, from entry 1, as
; `window_swap_upload` writes them, and with a window up the box's ink over
; them, as `msg_pace_vblank` left it: the ROM's colours do not carry it,
; and a band going with the box up drew the box's name in colour 2 black
; (2026-12-09, `vampires-dawn-klennar-s-title-and-the-box-swap-palettes`).
; A8.
.proc band_window_colours
.a8
    lda #1
    sta CGADD
    rep #$20
.a16
    win_lo window_cgram, WS_CGRAM
    inc a
    inc a
    sta A1T0L
    lda #((CGRAM_BASE - 1) * 2)
    sta DAS0L
    sep #$20
.a8
    win_bank window_cgram, WS_CGRAM
    sta A1B0
    stz DMAP0
    lda #<CGDATA
    sta BBAD0
    lda #$01
    sta MDMAEN
.if ::TEXT_INK_ENTRY > 0
    lda msg_open
    beq done
    lda f:MSG_INK
    bmi done                    ; $FF: no colour took it
    lda #INKS_FIRST_ENTRY
    sta CGADD
.repeat 2 * ::INKS_KEPT, K
    lda f:MSG_INK_WORD + K
    sta CGDATA
.endrepeat
done:
.endif
    rts
.endproc

; The band's fifteen colours, from entry 1 of its palette. A8.
.proc band_colours
.a8
    lda f:BAND_PAL
    asl a
    asl a
    asl a
    asl a
    inc a
    sta CGADD
    rep #$20
.a16
    lda f:BAND_COLORS
    clc
    adc #.loword(picture_data) + 2
    sta A1T0L
    lda #15 * 2
    sta DAS0L
    sep #$20
.a8
    lda #^picture_data
    sta A1B0
    stz DMAP0
    lda #<CGDATA
    sta BBAD0
    lda #$01
    sta MDMAEN
    rts
.endproc

; The window's tilemap's word address, from `MSG_SC`: where the map has it,
; or where a big picture moved it. A16 out.
.proc band_tilemap
.a8
    rep #$20
.a16
    lda f:MSG_SC
    and #$00FC
    xba
    rts
.endproc

; The layer's row under the band's row `BAND_RROW`, into `BAND_BUF`, if it
; fits in this vblank: from the column under the screen's left edge, in two
; pieces where the layer's two screens meet. ShowWindow's `sw_read_rows`.
; A8.
.proc band_read
.a8
.i16
    jsl f:vblank_line
.a16
    cmp #BAND_ROW_LATEST + 1
    sep #$20
.a8
    bcc fits
    rts                         ; next vblank
fits:
    lda #$80
    sta VMAIN
    lda #$81                    ; from the PPU to the RAM, two registers
    sta DMAP0
    lda #<VMDATALREAD
    sta BBAD0
    lda #^BAND_BUF
    sta A1B0
    rep #$20
.a16
    lda #.loword(BAND_BUF)
    sta A1T0L
    lda f:BAND_TOP
    clc
    adc f:BAND_RROW
    and #$00FF
    pha                         ; the screen's row
    lda scroll_y
    inc a
    lsr a
    lsr a
    lsr a
    clc
    adc 1, s
    and #31
    asl a
    asl a
    asl a
    asl a
    asl a
    sta 1, s                    ; the row's first word in a screen
    lda f:screen_x
    lsr a
    lsr a
    lsr a
    and #63
    sta f:BAND_T                ; the column
    and #31
    sta f:BAND_U                ; inside its screen
    lda f:BAND_T
    and #32
    asl a
    asl a
    asl a
    asl a
    asl a                       ; the screen: $400 words each
    sta f:BAND_V
    clc
    adc 1, s
    adc f:BAND_U
    adc #VRAM_ABOVE_MAP
    sta VMADDL
    jsr prefetched
    lda #32
    sec
    sbc f:BAND_U
    asl a
    sta DAS0L
    sep #$20
.a8
    lda #$01
    sta MDMAEN
    rep #$20
.a16
    lda f:BAND_V
    eor #$0400                  ; the other screen, from its left edge
    clc
    adc 1, s
    adc #VRAM_ABOVE_MAP
    sta VMADDL
    jsr prefetched
    pla
    lda f:BAND_U
    asl a
    beq one_piece               ; zero bytes would be 64 KB
    sta DAS0L                   ; `A1T0L` went on past the first piece
    sep #$20
.a8
    lda #$01
    sta MDMAEN
one_piece:
    sep #$20
.a8
    lda #BP_READ_DONE
    sta f:BAND_PHASE
    rts
; After writing VMADD for a read, the word read and thrown away: see
; `prefetched` in message_layer.s. A16, which it keeps.
prefetched:
.a16
    sep #$20
.a8
    lda VMDATALREAD
    lda VMDATALREAD + 1
    rep #$20
.a16
    rts
.endproc

; The row in `BAND_BUF` up, to row `BAND_PLANE_ROW + BAND_RROW` of the
; window's tilemap, if it fits in this vblank; after the last, the band is
; what `BAND_WANT` said, from the next frame. A8.
.proc band_put
.a8
.i16
    jsl f:vblank_line
.a16
    cmp #BAND_ROW_LATEST + 1
    sep #$20
.a8
    bcc fits
    rts                         ; next vblank
fits:
    lda #$80
    sta VMAIN
    lda f:BAND_RROW
    rep #$20
.a16
    and #$00FF
    clc
    adc #BAND_PLANE_ROW
    asl a
    asl a
    asl a
    asl a
    asl a                       ; 32 words a row
    sta f:BAND_T
    jsr band_tilemap
.a16
    clc
    adc f:BAND_T
    sta VMADDL
    lda #.loword(BAND_BUF)
    sta A1T0L
    lda #64
    sta DAS0L
    sep #$20
.a8
    lda #^BAND_BUF
    sta A1B0
    lda #$01
    sta DMAP0
    lda #<VMDATAL
    sta BBAD0
    lda #$01
    sta MDMAEN
    ; The next row, or the band done.
    lda f:BAND_RROW
    inc a
    sta f:BAND_RROW
    cmp f:BAND_ROWS
    beq last
    lda f:BAND_WANT
    cmp #BK_LAYER
    beq to_read
    lda #BP_MAKE
    bra next
to_read:
    lda #BP_READ
next:
    sta f:BAND_PHASE
    rts
last:
    lda f:BAND_WANT
    sta f:BAND_KIND
    lda #BP_IDLE
    sta f:BAND_PHASE
    rts
.endproc

; The band's scroll in `hdma_ofs_band`: none sideways, and the screen's line
; L shows the tilemap's line `vofs + 1 + L`, which has to be
; `L + 8 * (BAND_PLANE_ROW - BAND_TOP)`. A8.
.proc band_scroll
.a8
    rep #$20
.a16
    lda #0
    sta hdma_ofs_band
    lda #BAND_PLANE_ROW
    sec
    sbc f:BAND_TOP
    asl a
    asl a
    asl a
    dec a
    and #$00FF
    sta hdma_ofs_band + 2
    sep #$20
.a8
    rts
.endproc

; The HDMA's tables with no message up: the map above the band, the band,
; the map below; the masks at none —the objects show on the band's lines—.
; In the vblank. A8.
.proc band_tables
.a8
.i16
    jsr band_scroll
    ldx #0
    ldy #0
    lda f:BAND_TOP
    asl a
    asl a
    asl a
    sta f:BAND_T
    lda #0
    jsr band_stretch
    lda f:BAND_ROWS
    asl a
    asl a
    asl a
    sta f:BAND_T
    lda #1
    jsr band_stretch
    lda f:BAND_TOP
    clc
    adc f:BAND_ROWS
    asl a
    asl a
    asl a
    sta f:BAND_T
    lda #<LINES
    sec
    sbc f:BAND_T
    sta f:BAND_T
    lda #0
    jsr band_stretch
    lda #0
    sta hdma_sc, x              ; the ends
    sta hdma_ofs, y
    ; The channels: 1 and 2 at their tables, as `build_hdma` left them, 3
    ; and 6 at no mask.
    lda #<BG2HOFS
    sta BBAD2
    lda #<WOBJSEL
    sta BBAD3
    lda #<W12SEL
    sta BBAD6
    ldx #.loword(mask_none)
    stx A1T3L
    stx A1T6L
    lda #^mask_none
    sta A1B3
    sta A1B6
    rts
.endproc

; `BAND_T` lines of kind A —0 the map's, 1 the band's—, into `hdma_sc` at
; X and `hdma_ofs` at Y, which it leaves past them, in entries of at most
; 127. A8.
.proc band_stretch
.a8
.i16
    pha
more:
    lda f:BAND_T
    beq done
    cmp #128
    bcc last
    lda #127
last:
    sta hdma_sc, x
    sta hdma_ofs, y
    lda f:BAND_T
    sec
    sbc hdma_sc, x
    sta f:BAND_T
    lda 1, s
    beq map_kind
    lda f:MSG_SC
    sta hdma_sc + 1, x
    rep #$20
.a16
    lda #.loword(hdma_ofs_band)
    bra kind_done
map_kind:
.a8
    lda #>VRAM_ABOVE_MAP | MAP_LAYOUT
    sta hdma_sc + 1, x
    rep #$20
.a16
    lda #.loword(hdma_ofs_map)
kind_done:
    sta hdma_ofs + 1, y
    sep #$20
.a8
    inx
    inx
    iny
    iny
    iny
    bra more
done:
    pla
    rts
.endproc

; From `msg_hdma_build`, before its stretches: whether they carry the band
; —up, and beside the window—, from line 0. Its own tables are gone. Keeps
; X and Y.
.proc band_msg_start
.a8
.i16
    php
    sep #$20
.a8
    lda #0
    sta f:BAND_OWN
    sta f:BAND_MSG
    sta f:BAND_AT
    sta f:BAND_MOK
    lda f:BAND_KIND
    beq done
    jsr band_beside
    bcc done
    lda #1
    sta f:BAND_MOK
    jsr band_scroll
done:
    plp
    rtl
.endproc

; From `run_emit`, with a stretch of A lines of kind `MSG_RUN_KIND` at X and
; Y: if it is the map's and the band's lines are inside it, it goes out
; here as the map, the band and the map, and the carry is set; if not, A is
; kept, and the carry clear. Either way the line is counted. A8.
.proc band_run
.a8
.i16
    pha                         ; the lines
    lda f:BAND_MOK
    beq to_plain
    lda f:MSG_RUN_KIND
    beq of_the_map
to_plain:
    jmp plain
of_the_map:
    lda f:BAND_TOP
    asl a
    asl a
    asl a
    cmp f:BAND_AT
    bcc to_plain                ; it starts above this stretch
    sta f:BAND_V                ; where it starts
    lda f:BAND_ROWS
    asl a
    asl a
    asl a
    clc
    adc f:BAND_V
    sta f:BAND_V + 1            ; where it ends
    lda f:BAND_AT
    clc
    adc 1, s
    cmp f:BAND_V + 1
    bcc to_plain                ; it ends below this stretch
    sta f:BAND_U                ; where the stretch ends
    lda f:BAND_V
    sec
    sbc f:BAND_AT
    sta f:BAND_T
    lda #0
    jsr band_stretch
    lda f:BAND_V + 1
    sec
    sbc f:BAND_V
    sta f:BAND_T
    lda #1
    jsr band_stretch
    lda f:BAND_U
    sec
    sbc f:BAND_V + 1
    sta f:BAND_T
    lda #0
    jsr band_stretch
    lda #1
    sta f:BAND_MSG
    pla
    clc
    adc f:BAND_AT
    sta f:BAND_AT
    sec
    rtl
plain:
    lda 1, s
    clc
    adc f:BAND_AT
    sta f:BAND_AT
    pla
    clc
    rtl
.endproc

; --- palette 0 beside a window ---------------------------------------------
;
; **A band in palette 0, the window's, stays up beside a message's window
; when `SHARE_GAP` lines part them**: channel 5 writes the band's colours
; into palette 0 on the fifteen lines above the band, a colour a line, and
; the window's back on the fifteen below it, as a face's palette goes in
; on the window's lines —message_face.s—. Palette 0 is the window's on the
; rest of the screen, as with no band. Neither the map's cells nor the
; objects use palette 0, so nothing shows the swap. Vampires Dawn's
; Klennar fades its title in while Valnar says "What a lousy weather !"
; under it, with his face, and its cells leave the title no other palette:
; with the window winning, the title came back for the end of its fade out
; alone, 38 frames (2026-12-09,
; `vampires-dawn-klennar-s-title-shows-for-38-frames`).
;
; **Every colour is the HDMA's, none the CPU's**: the HDMA writes them on
; every frame, at its lines, wherever the vblank's work ended and even on
; a frame the main loop overran. The first version wrote the higher one's
; colours from the vblank, and a vblank that ran out —each half of a tint
; fade, the window's opening— dropped them: on Klennar the title took the
; window's colours on every other frame of a lightning, the box opened in
; the title's red, and with the title gone its name lost the box's ink
; (2026-12-09, `vampires-dawn-klennar-s-title-and-the-box-swap-palettes`).
; So **the channel runs while the band is up, with a window or not**
; —`band_vblank` turns it on too—: when a window opens, its colours are
; already being written below the band, and the opening's vblank only has
; to add the face's entries to the table, before `msg_hdma_build` makes
; the window show —`band_off`—. A band that comes while a window is up
; shows from the vblank after the one that turned the channel on.
;
; Channel 5 is the face's, so with a face up the table carries the face's
; entries too, on the window's lines, pointing at `MSG_FACE_DATA` as its
; tables in ROM do; when the band stops sharing, the face's table is the
; channel's again —`share_off`—. The table is built in RAM, in the vblank,
; when the window comes or goes, or its place or face changes
; —`SHARE_KEY`—. The colours its lines write are composed once per band
; and System, in the main loop —`share_compose`—, and `band_beside` keeps
; the band off a window's screen until they are.
;
; It needs fifteen lines above the band and fifteen below it
; —`share_fits`—, and a window fifteen lines from the band's: one closer
; still wins over it. Klennar's title is rows 11 to 15, lines 88 to 127,
; and the window at the bottom starts on 144, so it shares; at the top,
; ending on 80, or in the middle, it does not. A band that does not fit
; writes its colours from the vblank, as one of its own palette does, and
; goes when a window comes.

; In the main loop, from `band_tick`: the two sets of lines, if a band in
; palette 0 is up and they are not composed. A8.
.proc share_compose
.a8
.i16
    lda f:BAND_SLOT
    beq done
    lda f:BAND_PAL
    bne done
    lda f:SHARE_OK
    bne done
    ; The window's, from entry 1, as `band_window_colours` writes them.
    rep #$20
.a16
    win_lo window_cgram, WS_CGRAM
    inc a
    inc a
    sta temp
    sep #$20
.a8
    win_bank window_cgram, WS_CGRAM
    sta temp + 2
    ldx #0
    jsr share_fill
    ; The band's, as `band_colours` writes them.
    rep #$20
.a16
    lda f:BAND_COLORS
    clc
    adc #.loword(picture_data) + 2
    sta temp
    sep #$20
.a8
    lda #^picture_data
    sta temp + 2
    ldx #SHARE_GAP * SHARE_GROUP
    jsr share_fill
    lda #1
    sta f:SHARE_OK
done:
    rts
.endproc

; Fifteen lines from X in `SHARE_SYS`: entries 1 to 15 of palette 0, each
; colour from `[temp]`. A8.
.proc share_fill
.a8
.i16
    ldy #0
each:
    tya
    lsr a
    inc a                       ; the entry
    sta f:SHARE_SYS, x
    inx
    sta f:SHARE_SYS, x
    inx
    lda [temp], y
    sta f:SHARE_SYS, x
    inx
    iny
    lda [temp], y
    sta f:SHARE_SYS, x
    inx
    iny
    cpy #SHARE_GAP * 2
    bcc each
    rts
.endproc

; In the vblank, while a band in palette 0 is up and `share_fits`: channel
; 5 at the table, built again if the window came or went, or its place or
; its face changed —`SHARE_KEY`—, and the box's ink in the window's lines.
; From `band_vblank` with no window, from `band_off` in the vblank the
; window opens in, before `msg_hdma_build` makes it show, and from
; `band_with_window`. It writes no colour itself: see "palette 0 beside a
; window". Nothing past the vblank, where the HDMA reads the table. A8.
.proc share_vblank
.a8
.i16
    bit HVBJOY
    bpl done
.if ::TEXT_INK_ENTRY > 0
    jsr share_ink
.endif
    lda #0
    sta f:SHARE_AT
    lda msg_open
    beq key                     ; 0: no window
    lda f:MSG_FACE_HDMA
    beq faceless
    lda #4                      ; a face's colours in the table
    sta f:SHARE_AT
faceless:
    lda f:MSG_PLACE
    and #MSG_WHERE
    ora #8                      ; a window, and where
    ora f:SHARE_AT
key:
    cmp f:SHARE_KEY
    beq built
    sta f:SHARE_KEY
    jsr share_table
built:
    ; Channel 5 at the table, as `face_channel` sets it at a face's.
    rep #$20
.a16
    lda #.loword(SHARE_TABLE)
    sta A1T5L
    sep #$20
.a8
    lda #^SHARE_TABLE
    sta A1B5
    lda #^SHARE_SYS
    sta DASB5
    lda #$43                    ; indirect; two registers, two writes each
    sta DMAP5
    lda #<CGADD
    sta BBAD5
    lda #$20                    ; channel 5
    sta f:SHARE_CH5
done:
    rts
.endproc

; The carry set if the band, in palette 0, has room on the screen for its
; colours to go in above it and the window's back below it, and those
; colours are composed. A8; keeps X and Y.
.proc share_fits
.a8
.i16
    lda f:BAND_PAL
    bne no
    lda f:SHARE_OK
    beq no
    lda f:BAND_TOP
    asl a
    asl a
    asl a
    cmp #SHARE_GAP
    bcc no                      ; the band's first line, 15 or under
    lda f:BAND_TOP
    clc
    adc f:BAND_ROWS
    asl a
    asl a
    asl a
    cmp #<(LINES - SHARE_GAP + 1)
    bcs no                      ; and its last, 15 lines from the bottom
    sec
    rts
no:
    clc
    rts
.endproc

.if ::TEXT_INK_ENTRY > 0
; The window's line of the ink's entry carries the box's ink once a colour
; took it, `MSG_INK_WORD`: the ROM's colours `share_compose` took do not
; have it. Until a box takes one the System's colour stays, and after the
; box the last ink, as CGRAM keeps it. In the vblank, which the HDMA does
; not read in. A8.
SHARE_INK = SHARE_SYS + (INKS_FIRST_ENTRY - 1) * SHARE_GROUP + 2
.assert TEXT_INK_ENTRY < 16, error, "the box's ink is not in palette 0"
.proc share_ink
.a8
.i16
    bit HVBJOY
    bpl done
    lda f:MSG_INK
    bmi done                    ; $FF: no colour took it yet
.repeat ::INKS_KEPT, K
    lda f:MSG_INK_WORD + 2 * K
    sta f:SHARE_INK + SHARE_GROUP * K
    lda f:MSG_INK_WORD + 2 * K + 1
    sta f:SHARE_INK + SHARE_GROUP * K + 1
.endrepeat
done:
    rts
.endproc
.endif

; The last colour of each set, which a stretch of lines that writes nothing
; new writes again: see `share_table`.
SHARE_SYS_LAST  = .loword(SHARE_SYS) + (SHARE_GAP - 1) * SHARE_GROUP
SHARE_BAND_LAST = .loword(SHARE_BAND) + (SHARE_GAP - 1) * SHARE_GROUP

; `SHARE_TABLE` for the band's lines, and the window's face if one is up:
; the window's colours on the screen down to the fifteen lines above the
; band, the band's on those, the band's last written again on its own
; lines, the window's back on the fifteen below it, and the window's last
; again down to the end. The face's three entries go where the window
; starts, above the band or below it, as `face_table_top` has them; the
; band's lines and the gaps never cross them (`band_beside`). Which line a
; stretch that writes nothing new starts on is the last set's: it writes
; that set's last colour again, which is what palette 0 has there. In the
; vblank. A8.
.proc share_table
.a8
.i16
    ldx #0
    lda #0
    sta f:SHARE_AT
    jsr share_face_line
    bcc band_part
    lda f:BAND_TOP
    asl a
    asl a
    asl a
    cmp f:SHARE_W
    bcc band_part               ; the window below the band: its face after
    ; The window above the band, with a face: the face first.
    lda f:SHARE_W
    ldy #SHARE_SYS_LAST
    jsr share_hold_to
    jsr share_face
    lda #$FF
    sta f:SHARE_W               ; its face is in
band_part:
    lda f:BAND_TOP
    asl a
    asl a
    asl a
    sec
    sbc #SHARE_GAP
    ldy #SHARE_SYS_LAST
    jsr share_hold_to
    ldy #.loword(SHARE_BAND)
    jsr share_colours
    lda f:BAND_TOP
    clc
    adc f:BAND_ROWS
    asl a
    asl a
    asl a
    ldy #SHARE_BAND_LAST
    jsr share_hold_to
    ldy #.loword(SHARE_SYS)
    jsr share_colours
    lda f:SHARE_W
    cmp #$FF
    beq done                    ; no face, or it is in already
    ldy #SHARE_SYS_LAST
    jsr share_hold_to
    jsr share_face
done:
    lda #0
    sta f:SHARE_TABLE, x        ; the end
    rts
.endproc

; `SHARE_W` the first line of a window with a face, and the carry set; or
; $FF and the carry clear if no window is up, or it has no face. A8; keeps
; X and Y.
.proc share_face_line
.a8
.i16
    lda msg_open
    beq none
    lda f:MSG_FACE_HDMA
    beq none
    phx
    lda f:MSG_PLACE
    and #MSG_WHERE
    rep #$20
.a16
    and #$00FF
    asl a
    asl a                       ; four bytes per position
    tax
    sep #$20
.a8
    lda f:place_rows + 0, x
    sta f:SHARE_W
    plx
    sec
    rts
none:
    lda #$FF
    sta f:SHARE_W
    clc
    rts
.endproc

; The table's lines from `SHARE_AT` down to line A, writing Y's four bytes
; once. A8; X past them, Y kept.
.proc share_hold_to
.a8
.i16
    pha
    sec
    sbc f:SHARE_AT
    jsr share_hold
    pla
    sta f:SHARE_AT
    rts
.endproc

; Fifteen lines of the table, each one of the fifteen colours at Y. A8; X
; past them.
.proc share_colours
.a8
.i16
    lda #$80 | SHARE_GAP
    jsr share_entry
    lda f:SHARE_AT
    clc
    adc #SHARE_GAP
    sta f:SHARE_AT
    rts
.endproc

; A lines of the table that write Y's four bytes once: in entries of up to
; 127, an entry's seven bits. None for 0. A8; X past them.
.proc share_hold
.a8
.i16
    cmp #0
    beq done
more:
    cmp #128
    bcc last
    pha
    lda #127
    jsr share_entry
    pla
    sec
    sbc #127
    bra more
last:
    jsr share_entry
done:
    rts
.endproc

; The face's three entries from the window's first line: its fifteen
; colours one a line, its last held, and the map's fifteen back. A8; X
; past them.
.proc share_face
.a8
.i16
    lda #$80 | 15
    ldy #.loword(MSG_FACE_DATA)
    jsr share_entry
    lda #FACE_HOLD_LINES
    ldy #.loword(MSG_FACE_DATA) + 14 * 4
    jsr share_entry
    lda #$80 | 15
    ldy #.loword(MSG_FACE_DATA) + 15 * 4
    jsr share_entry
    lda f:SHARE_AT
    clc
    adc #FACE_END_LINE + 15
    sta f:SHARE_AT
    rts
.endproc

; An entry of the table at X: A its lines, Y where its four bytes are. A8;
; X past it.
.proc share_entry
.a8
.i16
    sta f:SHARE_TABLE, x
    inx
    rep #$20
.a16
    tya
    sta f:SHARE_TABLE, x
    sep #$20
.a8
    inx
    inx
    rts
.endproc

; In the vblank, when the band is not sharing palette 0: channel 5 the
; face's alone again, if the band had it. A8.
.proc share_off
.a8
.i16
    lda f:SHARE_CH5
    beq done
    lda #0
    sta f:SHARE_CH5
    lda #$FF
    sta f:SHARE_KEY
    lda f:MSG_FACE_HDMA
    beq done
    lda msg_open
    beq done
    jsl f:face_channel_far
done:
    rts
.endproc

.popseg

.pushseg
.segment "BSS"
; The band's scroll, which the HDMA's `hdma_ofs` points at on its lines: in
; bank 0 with the others, `hdma_ofs_window`'s.
hdma_ofs_band: .res 4
.popseg

.endif
