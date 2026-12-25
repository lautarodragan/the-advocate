.segment "CODE"

; --- what has to go inside the vblank, no matter what ----------------------
; OAM can only be written while the PPU is not reading it, that is, in the
; vblank. Building it takes its time —with thirty-odd characters, more than a
; millisecond— so building it and uploading it in the same vblank does not fit:
; the upload ends up falling outside and the objects show up anywhere.
;
; That is why the previous frame's is uploaded as soon as the vblank starts, and
; only afterwards is the next one built. The scroll goes along with it, so the
; background and the sprites correspond to the same moment.
.proc flush_video
.a8
.i16
    jsr push_oam
    ; The pictures' palettes, if a picture was put up or a ramp rebuilt one
    ; this frame: see `pic_flush`. Before the big picture's question: one
    ; that keeps the sprites shows the small ones over it —BIG_KEEPS in
    ; big_picture.s—, and they may come up after it.
    jsr pic_flush
    ; With a big picture up, BG1 and the sprites' VRAM are its own and the
    ; map is not on screen: none of what follows down to the message window
    ; goes up —poses, strips, the ChipSet's animation, palettes— and its own
    ; does instead. See big_picture.s.
    lda f:BIG_FLAGS
    lsr a                       ; BIG_ON
    bcc map_up
    jsl f:big_vblank + FAST
    jmp big_up
map_up:
    lda flash_ready
    beq no_flash2
    jsr upload_flash            ; the flash, or the tint, go before the
    lda #2                      ; poses and eat into their budget in this
    sta vq_cap                  ; same vblank
    bra no_tint
no_flash2:
    lda tint_ready
    beq no_tint
    jsr upload_tint
    lda #2
    sta vq_cap
no_tint:
    ; A `TileSubstitution`'s layer, the screen's 34 columns of it, in one
    ; go: 20 lines of the vblank, measured. It takes the rest of the budget —no pose,
    ; nor the ChipSet's animation step, nor the battle animation's frame:
    ; they wait with their flags set, as behind a window line that missed a
    ; vblank—, and what checks the clock after it, the window's line among
    ; them, finds less room. See `sub_bulk` in map_window.s.
    lda f:SUB_SEND
    beq no_sub
    jsr sub_upload
    stz vq_cap
    jmp no_anim_frame
no_sub:
    ; And a window line waiting also eats into their budget: it is 1920 bytes
    ; in a single DMA, almost four poses. With the usual five the vblank ends
    ; in the middle and the rest of the line is written with the screen on,
    ; that is, it is not written: a band of garbage is left in the window,
    ; **fixed**, and only on a map with many events moving. taro saw it in
    ; Lashe City on 2026-09-08 talking to the mechanic and the hobo; it showed
    ; up with the parallel events, which added nine characters that move and
    ; therefore nine poses to upload.
    lda msg_upload
.if ::WINDOW_SYSTEMS > 1
    ora f:WINDOW_SWAP           ; a System's window weighs about a line
.endif
    beq no_line
    lda #1
    sta vq_cap
    ; **And none, if that line already missed a vblank**: nor the ChipSet
    ; animation's step, which waits with `anim_pend` set. The line looks at
    ; the clock and waits when it is late —see `upload_line`—, and while it
    ; waits the poses get one a vblank, so the characters that animate
    ; queue faster than that drains: the queue stays full, and its one pose
    ; —up to 1024 bytes with the slot's zeroing— is in every vblank before
    ; the line. On The Frozen World's map 6, after EV0005's tint to black,
    ; seven flames kept it full and the line saw line 245 on every frame,
    ; past a bare window's `LINE_LATEST_BARE`: the box never opened and the
    ; screen stayed black (taro, 2026-11-16). A pose a frame late is the
    ; price; a line that never goes up was a hung game.
    lda msg_upload              ; a System's window does not wait like this
    beq no_line
    lda msg_waited
    beq no_line
    stz vq_cap
    bra line_first
no_line:
    ; And a map strip waiting —the row or column the camera uncovered— too.
    ; `push_strips` ran after the poses and until 2026-09-10 did not
    ; subtract anything, so in a vblank with all five poses its DMAs landed
    ; with the screen on and VRAM ignored them. The row was left undrawn until
    ; the camera went over it again. taro saw it playing on 2026-09-09, "sort
    ; of random", and EV0041 of map 8 reproduces it: the hero's jump queues new
    ; poses right when the camera crosses a row. Since 2026-12-11 the strips
    ; go before the poses —see below— and cannot be pushed out; the pose is
    ; still subtracted so that the window's line, after the poses, keeps the
    ; room it was measured with.
    lda row_addr
    ora row_addr + 1
    ora col_addr
    ora col_addr + 1
    beq no_strip
    lda vq_cap
    beq no_strip
    dec a
    sta vq_cap
no_strip:
    ; And a step of the ChipSet animation, which also comes out of this vblank:
    ; up to 26 background tiles, that is 1664 bytes, which is more than three
    ; poses. It is subtracted from the budget instead of setting it, so it adds
    ; to whatever the tint or a window line already took.
    jsr anim_flush
line_first:
    ; And the 2 KB of the battle animation's frame, if the tick asked for a
    ; new one. It is the most expensive thing uploaded in a vblank —four poses
    ; of the five— and it happens once every two frames. It goes **before**
    ; `vram_drain` for the same reason as `anim_flush`: what it takes has to
    ; come out of this vblank's budget, and three lines further down `vq_cap`
    ; is already reset for the next one. See `anim_drawing_dma`.
    ; **Whether it goes in this vblank was decided when the frame's objects
    ; were built**, `anim_drawing_oam`, which looked at what this used to: a
    ; window's line, which with the row on top ran the vblank past its end.
    ; The objects on the screen are the ones of the tiles in VRAM only if
    ; both go together.
    lda f:ANIMR_GO
    beq no_anim_frame
    lda #0
    sta f:ANIMR_GO
    sta f:ANIMB_UPLOAD
    jsl f:anim_drawing_dma
no_anim_frame:
    ; **The strips before the poses**, and the palettes and the scroll with
    ; them: a strip left out stays wrong on the screen until the camera goes
    ; over it again, and a pose left out goes up in the next vblank, a frame
    ; late. Until 2026-12-11 they went after the poses, which only counted
    ; themselves —`vq_cap`—, and a pose with its slot's zeroing costs three
    ; times one without: on The Way's E1Map1 five of the river's ripples ran
    ; the poses to line 261 and the panorama's row went up on the screen's
    ; lines, a band of the wrong panorama that stayed (task
    ; `a-vblank-s-poses-can-push-a-panorama-strip-past-it` in the tasks
    ; repository). Now the poses look at the clock as well: see
    ; `POSE_LATEST`.

    ; The flash palettes left pending from the previous frame, **all of
    ; them**: one per slot. See FAR_FLASH_PAL.
    ldx #$0000
other_flash:
    lda flash_ev + 7, x
    beq no_flash
    stz flash_ev + 7, x
    sta CGADD
    rep #$20
.a16
    txa
    asl a
    asl a                       ; from eight bytes per slot to thirty-two
    clc
    adc #.loword(FAR_FLASH_PAL)
    sta A1T0L
    lda #32
    sta DAS0L
    sep #$20
.a8
    lda #^FAR_FLASH_PAL
    sta A1B0
    lda #$00
    sta DMAP0
    lda #$22
    sta BBAD0
    lda #$01
    sta MDMAEN
no_flash:
    rep #$20
.a16
    txa
    clc
    adc #FLASH_STRIDE
    tax
    cmp #FLASH_MAX * FLASH_STRIDE
    sep #$20
.a8
    bcc other_flash

    ; And the battle animation's palette, if one just started, as the
    ; picture's and for the same reason: its entry falls above `SPRITE_CGRAM`
    ; and `upload_palettes` does not touch it. Only the entries that are the
    ; animation's, the palette's last: where it shares the palette, the first
    ; are the timer's digits', the drops' or the grains'.
    lda f:ANIMB_PAL
    beq no_anim_pal
    lda #0
    sta f:ANIMB_PAL
    lda f:ANIMP_CGADD           ; its entries alone: `anim_drawing_palette`
    sta CGADD
    rep #$20
.a16
    lda f:ANIMP_SRC
    sta A1T0L
    lda f:ANIMP_BYTES
    sta DAS0L
    sep #$20
.a8
    stz A1B0
    lda #$00
    sta DMAP0
    lda #$22
    sta BBAD0
    lda #$01
    sta MDMAEN
no_anim_pal:

    ; The two scroll registers are write-twice: first the low byte and then
    ; the high one.
    ; Each register is completed before moving on to the next. The scroll ones
    ; share a single latch among all planes, so interleaving the writes —BG1
    ; low, BG2 low, BG1 high, BG2 high— mixes the values and the plane ends up
    ; shifted within its cell, moving in place.
    lda screen_x                ; the camera plus the shake, if any
    sta BG1HOFS
    lda screen_x + 1
    sta BG1HOFS
    lda screen_x
    sta BG2HOFS
    lda screen_x + 1
    sta BG2HOFS

    lda scroll_y
    sta BG1VOFS
    lda scroll_y + 1
    sta BG1VOFS
    lda scroll_y
    sta BG2VOFS
    lda scroll_y + 1
    sta BG2VOFS

    jsr push_strips
.ifdef posed_stills
    jsl f:posed_drain           ; the cells of the events drawn into the map
.endif
    jsl f:pano_vblank           ; the panorama's scroll and strips, if any

.ifdef paint_table
    jsl f:paint_flush           ; a painted map's slots, before the poses
.endif
    jsl f:vram_drain + FAST     ; the poses this OAM already takes as uploaded
.ifdef VBLANK_PROBE
    jsl f:vblank_map_wrote      ; only in a test cartridge: see below
.endif
    lda #VQ_PER_FRAME
    sta vq_cap                  ; the coming vblank starts with everything
big_up:
.ifdef VBLANK_PROBE
    jsl f:vblank_stall          ; only in a test cartridge: see below
.endif
    ; **The ceiling**: a window's write that found no room for
    ; `WAIT_CEILING` vblanks in a row goes up under forced blank. See there.
    lda msg_upload
    beq no_line_ceiling
    lda msg_waited
    cmp #WAIT_CEILING
    bcs ceiling
no_line_ceiling:
.ifdef layer_text_on
    lda msg_open
    beq no_ceiling
    lda f:LAYER_LATE
    cmp #WAIT_CEILING
    bcc no_ceiling
.else
    bra no_ceiling
.endif
ceiling:
    lda #$80
    sta INIDISP
    sta vb_forced
.ifdef VBLANK_PROBE
    jsl f:vblank_forced_from
.endif
no_ceiling:

    ; And the message window's HDMA: on while there is one on screen, off when
    ; not. That is **all** it costs to open and close it; its own tilemap is
    ; already written since the map was loaded.
    ;
    ; The map's stretches of the scroll table carry this frame's camera, the
    ; same one just written to the registers: the HDMA writes them again and
    ; nothing changes. What changes is on the window's lines.
    ; First the compositor: the line it left ready, and the whole window when
    ; none are left.
.if ::WINDOW_SYSTEMS > 1
    ; Or, before it, the window of the System a `ChangeSystemGraphics`
    ; switched to, and the line waits for the next vblank: both would not
    ; fit. **The System first**: its `stamp_window` writes the ROM's cells,
    ; palette 0, over the face's, and a box's face steps go up with its
    ; lines. Behind them, the swap waited for the first vblank without a
    ; line, after the steps had put the face's side in palette 1, and the
    ; face came out in the window's colours: Asgar's on Vampires Dawn's
    ; graveyard, whose page changes the System right before his box
    ; (2026-12-04, task
    ; `vampires-dawn-a-face-in-the-wrong-palette-on-the-graveyard` in the
    ; tasks repository). Not with a big picture up, which has the window's
    ; tilemap elsewhere and puts it back with the current System's tiles
    ; when it ends: it waits for then.
    lda f:WINDOW_SWAP
    beq no_swap
    lda f:BIG_FLAGS
    lsr a                       ; BIG_ON
.if ::MESSAGE_FRAMES > 0
    bcc on_map
    ; Except where a game frames its messages with pictures: its scenes talk
    ; over a big picture in their frame. The window's tiles and palette are
    ; where the map has them, and its tilemap where `big_load` moved it; but
    ; one with a texture has the tiles' place until it goes.
    lda f:BIG_FLAGS
    and #BIG_TEXTURE
    bne no_swap
    jsl f:window_swap_upload
    jsl f:big_stamp_far + FAST
    bra no_upload
on_map:
.else
    bcs no_swap
.endif
    jsl f:window_swap_upload
    jsr stamp_window
    bra no_upload
no_swap:
.endif
    lda msg_upload
    beq no_upload
    jsl f:upload_line           ; and the face's step, if the line still fits
    VBLANK_WROTE 8
no_upload:
.if ::MESSAGE_FRAMES > 0
    ; Asked here and not inside, twice: the vblank a box opens in, with its
    ; last line going up in it, may end right at the last line `hdma_on`
    ; takes, and two calls for nothing put some boxes without a frame past
    ; it: the window came up a frame late, with letters already
    ; (2026-12-23, `test_boxes_around_screens.py` on bsnes).
    lda f:MSG_PLACE
    bpl not_beside              ; MSG_FRAMED
    jsl f:beside_vblank         ; the map's BG2 beside a frame: message_beside.s
not_beside:
.endif
    lda msg_state
    cmp #2
    bne no_finished
    lda msg_upload              ; its last line did not fit: next vblank
    bne no_finished
    jsl f:msg_face_put          ; a face changed in a window kept up goes
    bcs no_finished             ; in first: see message_face.s
.if ::MESSAGE_FRAMES > 0
    lda f:MSG_PLACE
    bpl nothing_beside
    jsl f:beside_wait           ; and what is beside a frame
    bcs no_finished
nothing_beside:
.endif
    ; Only while the vblank lasts: what follows builds the tables the HDMA
    ; reads while it draws. If this vblank ran out the window appears on
    ; the next one. See the battle animation's frame, above. A window
    ; without its background used to write its arrow's colours to CGRAM
    ; from here, on whatever line the vblank was on: they go up from
    ; `msg_arrow` now, when they fit.
    bit HVBJOY
    bpl no_finished
    ; `msg_state` to 0, or to 1 for a box whose lines were blanked and is
    ; typed from here: see message_pace.s.
    jsl f:msg_opened
    lda #1
    sta msg_open
.ifdef BAND_PICTURES
    jsl f:band_off              ; the band gives the window its place, or
                                ; shares the screen with it: band.s
.endif
    ; The tables for where this window goes, which `msg_start` decided: here
    ; and not there because the previous window may still be on screen this
    ; frame, and the HDMA reads its tables while it draws.
    jsl msg_hdma_build
no_finished:

    lda msg_open
    beq no_window
.ifdef BAND_PICTURES
    jsl f:band_msg_tables       ; a band that came or went: band.s
.endif
    jsl msg_arrow               ; the arrow of a message waiting for a key
    jsr ceiling_off             ; the window's writes are done
    ; The camera, which every stretch of the map points at; the window's
    ; own scroll does not move, and `msg_hdma_build` wrote it.
    rep #$20
.a16
    lda screen_x
    sta hdma_ofs_map
    lda scroll_y
    sta hdma_ofs_map + 2
    sep #$20
.a8
.ifdef BAND_PICTURES
    jsl f:band_with_window      ; and a band beside the window: band.s
.endif
    jsl f:pano_hdma             ; BG2 is the panorama's in mode 3
    ; And the big picture's wave, if there is one: its flag is its channel.
    lda f:BIG_FLAGS
    and #BIG_WAVE_ON
    ora #HDMA_WINDOW
    ora f:PANO_HDMA             ; and BG1's mask, in a flattened map
    ora f:MSG_FACE_HDMA         ; and a face's palette, on the window's lines
.ifdef BAND_PICTURES
    ora f:SHARE_CH5             ; or the band's and the window's: band.s
.endif
.ifdef veil_maps
    ora f:VEIL_HDMA             ; and the veil's screens: see veil.s
.endif
.ifdef VBLANK_PROBE
    jsl f:vblank_edge           ; only in a test cartridge: see below
.endif
.ifdef SHADOW_PICTURES
    jsl f:shadow_hdma           ; and a shadow's window: see shadow.s
.endif
.ifdef SCREEN_HOLES
    ldx HOLE_NUM                ; and a hole in the black: screen_hole.s.
    beq :+                      ; Asked here, and not in the routine: these
    jsl f:hole_hdma             ; are the vblank's last cycles, and a window
:                               ; that opens may miss them —`hdma_on`—
.endif
.ifdef bush_window_maps
    xba                         ; and the hero's feet in a bush: asked here
    lda a:BUSH_WIN              ; too, for the same cycles. See bush_window.s
    beq :+
    xba
    jsl f:bush_window_hdma
    xba
:   xba
.endif
    jsl f:hdma_on               ; if the vblank has room left for it
    bcc on
    jsl f:msg_not_up            ; it had none: the box waits for its window
    bra on
no_window:
.ifdef BAND_PICTURES
    ; Or a picture's band, which takes the window's HDMA when no message
    ; does: see band.s.
    jsl f:band_vblank
.ifdef SCREEN_HOLES
    bcs not_the_hole_s
.else
    bcs on
.endif
.endif
.ifdef SHOW_WINDOW_SLOTS
    ; Or the game's windows, which take the window's HDMA when no message
    ; does: see show_window.s.
    jsl f:sw_vblank
.ifdef SCREEN_HOLES
    bcs not_the_hole_s
.else
    bcs on
.endif
.endif
    ; Only while the vblank lasts, as when the window turns on: turned off
    ; in the middle of a frame, a face's channel would leave its colours in
    ; palette 1 —the map's— without the lines that put the map's back. The
    ; window stays up one frame more, and the next vblank turns it off.
    bit HVBJOY
    bpl not_traded
    lda f:BIG_FLAGS
    and #BIG_WAVE_ON
.ifdef SHADOW_PICTURES
    jsl f:shadow_hdma           ; and a shadow's window: see shadow.s
.endif
.ifdef SCREEN_HOLES
    ldx HOLE_NUM                ; and a hole in the black: screen_hole.s.
    beq :+                      ; Asked here, and not in the routine: these
    jsl f:hole_hdma             ; are the vblank's last cycles, and a window
:                               ; that opens may miss them —`hdma_on`—
.endif
.ifdef bush_window_maps
    xba                         ; and the hero's feet in a bush: asked here
    lda a:BUSH_WIN              ; too, for the same cycles. See bush_window.s
    beq :+
    xba
    jsl f:bush_window_hdma
    xba
:   xba
.endif
    sta HDMAEN
    ; Without HDMA the object mask stays as the last line left it, which is
    ; on: it is turned off by hand, like BG2SC down here.
.ifdef SHADOW_PICTURES
    jsl f:shadow_wobjsel        ; with a shadow's math window, if one is up
.else
    stz WOBJSEL
.endif
.ifdef SCREEN_HOLES
    jsl f:hole_wobjsel          ; or a hole's: screen_hole.s
.endif
.ifdef bush_window_maps
    jsl f:bush_window_wobjsel   ; or the bush's: bush_window.s
.endif
    stz W12SEL                  ; and BG1's, in a flattened map
    ; BG2SC has to be restored by hand: the HDMA left it with the window's
    ; tilemap on the last line it wrote, and without HDMA nobody touches it
    ; again. It costs two instructions and saves having to remember this when
    ; closing a message.
    lda #>VRAM_ABOVE_MAP | MAP_LAYOUT
    sta BG2SC
    ; And BG1's tilemap and the two bases, if the window that closed traded
    ; BG1 and BG2 over a painting: see `msg_swap_build`.
    lda f:MSG_SWAP
    beq not_traded
    lda #0
    sta f:MSG_SWAP
    lda f:BIG_FLAGS
    lsr a                       ; a big picture put up since owns BG1: leave it
    bcs not_traded
    phx
    ldx map_ofs
    lda f:map_table + M_VRAM_MAP + 1, x
    ora #MAP_LAYOUT
    sta BG1SC
    lda f:map_table + M_BG12NBA_VALUE, x
    sta BG12NBA
    plx
.ifdef SCREEN_HOLES
    bra not_traded
not_the_hole_s:
    ; A band's or a ShowWindow's lines have the windows: no hole meanwhile.
    jsl f:hole_off
    bra on
.endif
not_traded:

    ; And last of all, the master brightness.
    ;
    ; **INIDISP is written only here**, and that is not neatness: it is what
    ; makes the brightness change between two frames and not in the middle of
    ; one. Writing it from the loop draws the frame split —the top with the old
    ; brightness and the bottom with the new—, which is exactly the defect seen
    ; on every teleport: the screen came back on when the load finished, that
    ; is, mid-frame, and on top of that with the old map's scroll and OAM,
    ; because those are also written here and only in the vblank.
    ;
    ; Whoever wants to change the brightness writes `brightness` and waits for the
    ; next vblank, just as whoever moves a sprite writes OAM and waits. The only
    ; exception is a load's forced blank, which `fade_tick` writes by hand:
    ; there the screen is already black and the change does not show.
on:
    jsr ceiling_off             ; a window without `msg_arrow`'s writes
    jsl f:fade_mosaic           ; the teleport's, if it asks for it
    lda brightness
    sta INIDISP
.ifdef VBLANK_PROBE
    jsl f:vblank_probe          ; only in a test cartridge: see below
.a16
    sta f:VBLANK_END_LINE
    sep #$20
.a8
.endif
    rts
.endproc

; HDMAEN = A, the window's channels and what goes with them, **only while
; the vblank has a whole line left**. A channel is set up at the top of the
; frame, for the channels on at that moment, and one turned on after it runs
; that frame from wherever its table was left the frame before: past its
; end, reading as a table whatever the ROM has there. A face's channel
; writes CGRAM, and what it wrote stayed. Late, HDMAEN stays as it was for
; one more frame, and the next vblank writes it.
;
; **The line and not `HVBJOY`**, which is what asked until 2026-12-19: it
; still says vblank in line 261's last cycles, and the write that came after
; it landed past the top of the frame. A box that opened in a vblank that
; ended right there lost a colour of the map for good in snes9x, and most of
; them in bsnes: Unterwegs in Düsterburg's map 1, task
; `unterwegs-in-dusterburg-purple-specks-on-the-first-map` in the tasks
; repository, and `tests/test_edge.py` of the test game. From the read of
; the line to the write there are some forty cycles, a quarter of a line;
; nothing interrupts in between but the NMI, on line 225, and the music's
; IRQ, far from here. A8; keeps A, X and Y. The carry clear if it was written,
; set if it was late.
HDMA_LATEST = 261 - 1
.pushseg
.segment "FAR3"
.proc hdma_on
.a8
.i16
    pha
    lda f:STAT78                ; resets the counters' flip-flop
    lda f:SLHV                  ; latches them
    lda f:OPVCT
    xba
    lda f:OPVCT
    and #$01                    ; the ninth bit; the rest is open bus
    xba
    rep #$20
.a16
    cmp #LINES + 1
    bcc late                    ; on the screen's lines: the vblank is over
    cmp #HDMA_LATEST + 1
    bcs late
    sep #$20
.a8
    pla
    sta f:HDMAEN
    rtl                         ; the carry clear, from the last `cmp`
late:
    sep #$20
.a8
    pla
    sec
    rtl
.endproc
.popseg

; How many vblanks in a row a window's write may find no room before it
; goes up under forced blank: a line of a box —`msg_waited`, see
; `upload_line`— or a step of the layer above that holds the box
; —`LAYER_LATE`, see `msg_layer_steps`—. From there on `flush_video` sets
; INIDISP's bit 7 before the window's writes and gives `brightness` back
; after them —`ceiling_off`—, and `vblank_line` says they all fit: VRAM and
; CGRAM take a write in forced blank wherever the beam is. **The price is
; black lines on that one frame**, as many as the writes run past the
; vblank's last line, and none when they still end inside it. Measured
; on A Blurred Line's memory with its vblank filled up to line 251 by a
; test cartridge's probe (`VBLANK_STALL`, 2026-11-16): the blank ended on
; the screen's lines 1 to 24 —a line's 1920 bytes alone, some 4; with the
; layer above's tiles read in the same vblank, 16 to 24—. No scene of the
; game was seen to reach it.
;
; Without it, a cost present before the window on every vblank —the tint,
; the flash, the strips, the panorama, a painted map's slots— would hold a
; box forever, and with it the game: it happened with the poses on The
; Frozen World's map 6 (2026-11-16), which the second chance fixed
; —`flush_video` gives a line that missed one vblank the next one's room—,
; but nothing bounded what is left before it.
;
; **Two**: the first miss is the normal one, a vblank too full this frame;
; the second comes after the second chance cleared everything that can
; wait, so what is left is a cost of every frame and waiting a third does
; not change it. And while a line waits past its first miss the poses and
; the ChipSet's steps do not go up —the characters stand still—, which is
; worse than a few black lines once.
WAIT_CEILING = 2

; The forced blank of `WAIT_CEILING`, off: the master brightness back, on
; whatever line the window's writes ended. The same `brightness` the end
; of `flush_video` writes, so it does not split the frame.
.proc ceiling_off
.a8
.i16
    lda vb_forced
    beq done
    stz vb_forced
    lda brightness
    sta INIDISP
.ifdef VBLANK_PROBE
    jsl f:vblank_forced_to
.endif
done:
    rts
.endproc

.ifdef VBLANK_PROBE
; Where `flush_video` ended, in a test cartridge that asks for it —its
; converter's `--vblank-probe`—: the line the PPU was on, 225 to 261
; inside the vblank and 0 to 224 past its end, on the screen's lines. And
; the latest line one of the message window's writes to VRAM, CGRAM or the
; HDMA's tables ended on —`VBLANK_WROTE`, in registers.s—, with the
; screen's lines counted past 261 (262 and on) so that the latest is the
; largest; a test clears it before each frame. The ROM that gets played
; does not carry this: it costs every vblank a few lines of code. See
; `VBLANK_WRITES_END`.
.pushseg
.segment "FARBSS"
VBLANK_END_LINE: .res 2
VBLANK_WRITES_LINE: .res 2
; And, for a test of `WAIT_CEILING`: the line `upload_line` read on its
; last call —`vblank_line`'s, $FFFF on the screen's lines—; the vblanks
; that went into forced blank, and on which lines its last one started and
; ended, counted as `VBLANK_WRITES_LINE`'s; and a line the test writes,
; up to which `flush_video` waits before the window's work, to fill the
; vblank as a heavy map would. 0: it does not wait.
VBLANK_UPLOAD_LINE: .res 2
VBLANK_FORCED_N: .res 2
VBLANK_FORCED_FROM: .res 2
VBLANK_FORCED_TO: .res 2
VBLANK_STALL: .res 2
; And one more a test writes: with it, every vblank with a window up turns
; the HDMA off and waits to line 261, and this many turns of a loop more,
; right before it turns it back on: the last instants a window can open on.
; 0: it does not wait. See `hdma_on`.
VBLANK_EDGE: .res 2
; And the latest line on which the map's uploads to VRAM ended —the poses,
; the map's strips, the panorama's—, counted as `VBLANK_WRITES_LINE`; a
; test clears it before each frame. See `tests/test_carousel.py`.
VBLANK_MAP_LINE: .res 2
.popseg
.pushseg
.segment "FAR3"
.proc vblank_probe
.a8
.i16
    lda f:STAT78                ; resets the counters' flip-flop
    lda f:SLHV                  ; latches them
    lda f:OPVCT
    xba
    lda f:OPVCT
    and #$01                    ; the ninth bit; the rest is open bus
    xba
    rep #$20
.a16
    rtl                         ; A16 out: the line
.endproc

.proc vblank_wrote
.a16
.i16
    sep #$20
.a8
    jsl vblank_probe
.a16
    cmp #LINES + 1
    bcs in_vblank
    adc #262                    ; the carry is clear
in_vblank:
    cmp f:VBLANK_WRITES_LINE
    bcc earlier
    sta f:VBLANK_WRITES_LINE
earlier:
    rtl
.endproc

; The line, as `vblank_wrote` counts it. A8 in, A16 out.
.proc probe_counted
.a8
.i16
    jsl vblank_probe
.a16
    cmp #LINES + 1
    bcs in_vblank
    adc #262                    ; the carry is clear
in_vblank:
    rtl
.endproc

; `VBLANK_MAP_LINE`, after one of the map's uploads. A8; keeps
; everything.
.proc vblank_map_wrote
.a8
.i16
    php
    rep #$20
.a16
    pha
    sep #$20
.a8
    jsl probe_counted
.a16
    cmp f:VBLANK_MAP_LINE
    bcc earlier
    sta f:VBLANK_MAP_LINE
earlier:
    pla
    plp
    rtl
.endproc

.proc vblank_forced_from
.a8
.i16
    php
    jsl probe_counted
.a16
    sta f:VBLANK_FORCED_FROM
    lda f:VBLANK_FORCED_N
    inc a
    sta f:VBLANK_FORCED_N
    plp
    rtl
.endproc

.proc vblank_forced_to
.a8
.i16
    php
    jsl probe_counted
.a16
    sta f:VBLANK_FORCED_TO
    plp
    rtl
.endproc

.proc vblank_edge
.a8
.i16
    php
    pha
    rep #$20
.a16
    lda f:VBLANK_EDGE
    beq done
    sep #$20
.a8
    lda #0
    sta f:HDMAEN
to_last:
    sep #$20
.a8
    jsl vblank_probe
.a16
    cmp #LINES + 1
    bcc done                    ; on the screen's lines: the vblank is over
    cmp #261
    bcc to_last
    lda f:VBLANK_EDGE
turn:
    dec a
    bne turn
done:
    sep #$20
.a8
    pla
    plp
    rtl
.endproc

.proc vblank_stall
.a8
.i16
    php
    rep #$20
.a16
    lda f:VBLANK_STALL
    beq done
spin:
    sep #$20
.a8
    jsl vblank_probe
.a16
    cmp #LINES + 1
    bcc done                    ; on the screen's lines: the vblank is over
    cmp f:VBLANK_STALL
    bcc spin
done:
    plp
    rtl
.endproc
.popseg
.endif

; Uploads Y bytes from RAM address X to VRAM, which has already been pointed.
.proc dma_a_vram
.a8
.i16
    stx A1T0L
    lda strip_bank              ; 0 this pass's strip, $7E the spare one
    sta A1B0
    sty DAS0L
    lda #$01
    sta DMAP0                   ; two registers, word by word
    lda #$18
    sta BBAD0                   ; destination: VMDATAL
    lda #$01
    sta MDMAEN
    rts
.endproc

; The strips stream_map left built. They go here and not where they are built
; because VRAM can only be written in the vblank; building them inside would
; not fit.
.proc push_strips
.a8
.i16
.ifdef shade_maps
    jsl f:shade_push            ; BG3's, before the addresses go: shade.s
.endif
    ; Four strips at most: the column and row this pass built, and the spare
    ; ones it left saved if the camera uncovered two on one axis. Each one is
    ; uploaded on its own, and an address at zero means there is none.
    ldx col_addr_b
    beq no_column_b
    stx strip_vram
    ldx #.loword(FAR_STRIP_COL)
    stx strip_of
    lda #^FAR_STRIP_COL
    sta strip_bank
    jsr push_one_column
no_column_b:
    ldx col_addr
    beq no_column
    stx strip_vram
    ldx #.loword(strip_col)
    stx strip_of
    stz strip_bank
    jsr push_one_column
no_column:

    ldx row_addr_b
    beq no_row_b
    stx strip_vram
    ldx #.loword(FAR_STRIP_ROW)
    stx strip_of
    lda #^FAR_STRIP_ROW
    sta strip_bank
    jsr push_one_row
no_row_b:
    ldx row_addr
    beq no_row
    stx strip_vram
    ldx #.loword(strip_row)
    stx strip_of
    stz strip_bank
    jsr push_one_row
no_row:
    ; All four consumed, also discarding the ones that were not uploaded for
    ; being at zero: what was not built this pass is not built on the next.
    rep #$20
.a16
    stz col_addr
    stz col_addr_b
    stz row_addr
    stz row_addr_b
    sep #$20
.a8
    rts
.endproc

; The layer `sub_bulk` left in `SUB_BUF`: its 34 columns, from the window's
; column `SUB_COL`, one DMA each down the column —the PPU advancing 32 words
; a write, as in `push_one_column`—. The source is one run, so the channel's
; address carries on from one DMA to the next by itself, and the loop only
; points VRAM at the next column and restarts the count: the cost that is
; not the bytes is a few cycles a column. A8 in and out.
.proc sub_upload
.a8
.i16
    lda #$81                    ; advance 32 words after the high byte
    sta VMAIN
    lda #$01
    sta DMAP0                   ; two registers, word by word
    lda #$18
    sta BBAD0                   ; destination: VMDATAL
    lda #^SUB_BUF
    sta A1B0
    ldx #.loword(SUB_BUF)
    stx A1T0L
    stz DAS0L + 1               ; a column is under 256 bytes: only the low
                                ; byte of the count is written below
    ; The first column's VRAM word: `build_column`'s, from the window column.
    rep #$20
.a16
    lda f:SUB_COL
    and #(WINDOW_COLS - 1)
    sta temp
    and #$001F
    sta temp + 2
    lda temp
    and #$0020                  ; the right screen lives 1024 words on
    asl a
    asl a
    asl a
    asl a
    asl a
    ora temp + 2
    sta temp
    lda f:SUB_SEND
    lsr a                       ; SUB_BG
    bcs background
    lda #VRAM_ABOVE_MAP         ; the upper layer: its own tilemap, at a
    bra base                    ; multiple of the window, see `push_one_row`
background:
    lda f:FAR_VRAM_MAP
base:
    ora temp
    tax
    sep #$20
.a8
    ldy #SUB_COLS
column:
    stx VMADDL
    lda #(WINDOW_ROWS * 2)
    sta DAS0L
    lda #$01
    sta MDMAEN
    inx
    txa
    and #$1F
    bne same_screen
    ; Past a screen's last column, into the other screen's first: back 32
    ; and across the 1024 words between the two. Both start at multiples of
    ; 2048, so across is the bit.
    rep #$20
.a16
    txa
    sec
    sbc #32
    eor #1024
    tax
    sep #$20
.a8
same_screen:
    dey
    bne column
    lda #0
    sta f:SUB_SEND
    rts
.endproc

; One tilemap column to VRAM: to word `strip_vram`, from `strip_of` in bank
; `strip_bank`. It takes one DMA per layer, because the PPU can advance by 32
; words after each write, which is exactly what a tilemap row measures.
;
; The two variables **advance as the strip is consumed**, and `temp` is not
; used for that even though it is at hand: `fill_window` keeps there the
; column number it is on and reads it **after** calling `push_strips`, so
; overwriting it breaks its loop. It cost a whole suite run with all 957
; visible cells different, on 2026-09-22.
.proc push_one_column
.a8
.i16
    lda #$81                    ; advance 32 words after the high byte
    sta VMAIN
    ldx strip_vram
    stx VMADDL
    ldx strip_of
    ldy #(WINDOW_ROWS * 2)
    jsr dma_a_vram
    ; Not in a map whose panorama is BG2: its tilemap is the panorama's.
    lda f:PANO_ON
    cmp #3
    bne upper_column
    rts
upper_column:

    ; The upper layer: the same slot in its tilemap, and its strip right after
    ; the other in RAM. The slot comes from masking and not from adding a fixed
    ; distance because the background's tilemap is not always in the same
    ; place —see LAYOUT_WINDOW_BOTH—; it is enough that both start at
    ; multiples of 2048 words, which the converter checks for the background's.
    rep #$20
.a16
    lda strip_vram
    and #(WINDOW_COLS * WINDOW_ROWS - 1)
    ora #VRAM_ABOVE_MAP
    sta strip_vram
    lda strip_of
    clc
    adc #(WINDOW_ROWS * 2)
    sta strip_of
    sep #$20
.a8
    ldx strip_vram
    stx VMADDL
    ldx strip_of
    ldy #(WINDOW_ROWS * 2)
    jsr dma_a_vram
    rts
.endproc

; And a row, which takes four: the two 32x32 screens are not contiguous —the
; right one lives 1024 words further on— and the upper layer lives in its own
; tilemap. The order is: background left, background right, upper left, upper
; right, and each step advances both variables.
;
; The upper layer is reached by masking the address, here and in
; `push_one_column`, and that requires its tilemap to start at a multiple of
; the window's size.
.assert VRAM_ABOVE_MAP .mod (WINDOW_COLS * WINDOW_ROWS) = 0, error, "the upper tilemap cannot be masked"
.proc push_one_row
.a8
.i16
    lda #$80                    ; advance one word: the row is contiguous
    sta VMAIN
    ldx strip_vram
    stx VMADDL
    ldx strip_of
    ldy #WINDOW_COLS            ; slots 0 to 31, the left screen
    jsr dma_a_vram
    rep #$20
.a16
    lda #1024                   ; the right screen lives here
    jsr row_next
    ; Not in a map whose panorama is BG2: its tilemap is the panorama's.
    sep #$20
.a8
    lda f:PANO_ON
    cmp #3
    bne upper_row
    rts
upper_row:
    rep #$20
.a16
    ; And the upper layer: the same row on its tilemap's left screen. It is
    ; masked with ten bits and not eleven to take off the 1024 the previous
    ; step already added.
    lda strip_vram
    and #(WINDOW_COLS * WINDOW_ROWS / 2 - 1)
    ora #VRAM_ABOVE_MAP
    jsr row_in_a
    lda #1024                   ; and its right half
    jsr row_next
    sep #$20
.a8
    rts
.endproc

; The next half row: moves VRAM by what A says —in words— and the source by the
; 64 bytes half a row measures, and uploads it. It enters and leaves with a
; sixteen-bit A, which is what lets the three calls above be chained.
.proc row_next
.a16
.i16
    clc
    adc strip_vram
    ; And it falls through into `row_in_a`, which is the same step with the
    ; address already done.
.endproc
.proc row_in_a
.a16
.i16
    sta strip_vram
    lda strip_of
    clc
    adc #WINDOW_COLS
    sta strip_of
    sep #$20
.a8
    ldx strip_vram
    stx VMADDL
    ldx strip_of
    ldy #WINDOW_COLS
    jsr dma_a_vram
    rep #$20
.a16
    rts
.endproc
