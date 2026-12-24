; --- `PlayMovie` ------------------------------------------------------------
;
; A movie of the game, from the MSU-1: its pictures from the `.msu`, through
; the data port, and its sound as a track. `OP_MOVIE` plays one inside the
; page, on a screen of its own, and the map comes back when it ends. Without
; an MSU-1, or with a `.msu` that is not this cartridge's, nothing is played
; and the page goes on. **Only a cartridge that plays a movie carries any of
; this**: `MOVIES`, which the converter writes with the rest of the `.msu`'s
; tables, is how many it plays.
;
; What a movie is on the console —the size, how many fields a picture lasts,
; where each part of it goes— is decided by the converter and comes in the
; movie's row of `movie_table`: `Layout::record` in rm2k-snes-movies, whose
; module says why it is laid out so. The stream is that crate's too. Here,
; only how it is played.
;
; **How a picture gets to the screen.** It is in the middle, black above and
; below. From the line under it to the line above it in the next field the
; screen is off and VRAM takes a DMA from `$2001`, some 165 bytes a line. A
; picture goes up in as many parts as fields it lasts, one a field; the ones
; before the last have two places in VRAM, used in turn, so they never touch
; what is shown, and the last has one: while it goes up the screen is off,
; and when it comes back on the new picture is the one there, with its
; palette and the tilemap of the place just filled, written in the same gap.
; No field shows a mix of two pictures.
;
; **The clock is the line under the picture**, the vertical IRQ, which this
; takes from `irq_music` and gives back: with interrupts masked a `wai` still
; wakes on it, and nothing vectors. The NMI goes on counting fields in
; `boot_frames`, and that is how a field that was lost is known: `MV_FIELDS`
; is that count at each wake, and each picture has the field it is due in.
;
; **A picture that is late is not shown: the ones up to where the sound is
; by now are skipped**, with a seek, so the pictures catch up with the track
; and never drift from it. That is what happens after anything that takes
; longer than a field —the seek itself—, and after a row that came with the
; wrong number: each row of tiles and each palette is preceded in the stream
; by two bytes that count them, because the FX Pak serves the port from a
; buffer it refills from its card, and if the card falls behind the console
; reads what was there before without a word. On an emulator neither happens
; unless the `.msu` is damaged, which is how the test game's
; `test_movie.py` gets there.
;
; **The screen comes back on in the horizontal blank**, `mv_screen_on`:
; anywhere else in a line the PPU has not fetched that line's tiles and draws
; what its registers held, a dash above the picture that changes colour —on
; the console and on Mesen, not on snes9x or bsnes (2026-12-22)—.
;
; NTSC: a movie is converted at the console's 60.0988 fields a second.

.if ::MOVIES > 0

; `SLHV`, which latches the counters, and `OPVCT`, the vertical one, are in
; text_layer.s.
MV_LINES = 262

; The two tilemaps, a word address: `MAPS_VRAM` in rm2k-snes-movies'
; layout.rs, which the places of the tiles stay under.
MV_MAPS = $7800
; The most parts a picture has, which is the columns of the row's three
; tables: `MOST_FIELDS` there.
MV_PARTS_MOST = 4
; The fields a seek is given before the picture it lands on: the pictures
; skipped are the ones due before that. A guess that corrects itself —a
; seek that takes longer skips again—, from what a seek costs on the FX Pak
; with a save file: it checksums the SRAM first, 1.5 ms a kilobyte, so 48 ms
; for 32 KB ("a save reaches the FX Pak's card" in msu1.s), which is three
; fields, and then
; it reads the card; and one field goes in waiting for the line.
MV_SEEK_FIELDS = 6

; `MV_STATE`, for the tests: what the last `PlayMovie` did. Nothing clears it
; at boot, so before the first one it is whatever the RAM came with.
MV_NO_MSU  = 3
MV_PLAYING = 1
MV_DONE    = 2

.segment "FARBSS"
; The movie's row of `movie_table`, copied: `Layout::record`, behind where
; its entry starts in the `.msu`.
MV_ROW:       .res MOVIE_ROW
MV_AT       = MV_ROW            ; 4 bytes
MV_PICTURES = MV_ROW + 4
MV_TRACK    = MV_ROW + 6        ; 0: no sound
MV_PARTS2   = MV_ROW + 8        ; the parts, times 2
MV_ROW_BYTES = MV_ROW + 10
MV_OFF_LINE = MV_ROW + 12       ; the line under the picture
MV_SCROLL   = MV_ROW + 14
MV_STEP     = MV_ROW + 16       ; a picture's bytes in the stream, 4 bytes
MV_NUMBERS  = MV_ROW + 20       ; and its numbers
MV_BLACK    = MV_ROW + 22       ; the lines without picture: for the tests
MV_ROWS     = MV_ROW + 24       ; per part, its rows of tiles
MV_VRAM0    = MV_ROW + 24 + 2 * MV_PARTS_MOST ; and where it goes, in each
MV_VRAM1    = MV_VRAM0 + 2 * MV_PARTS_MOST    ; of the two places
MV_BLANK    = MV_VRAM1 + 2 * MV_PARTS_MOST    ; the tile around the picture
.assert MV_BLANK + 2 = MV_ROW + MOVIE_ROW, error, "movie_table's row is not the one movie.s reads"

; What a movie starts at zero, in one run.
MV_ZEROED:
MV_NUMBER:  .res 2              ; the next row's
MV_FIRST:   .res 2              ; the next picture's first
MV_PART:    .res 2              ; times 2
MV_BUFFER:  .res 2              ; the place being filled: 0, or MV_VRAM1 - MV_VRAM0
MV_PIC:     .res 2              ; the picture going up
MV_FIELDS:  .res 2              ; fields counted at the last wake
MV_DUE:     .res 2              ; the field after which `MV_PIC` starts going up
; For the tests: pictures shown and skipped, rows that came with a wrong
; number, and the most lines a part took from `MV_OFF_LINE` to the screen
; back on, which has to stay under `MV_BLACK`.
MV_SHOWN:   .res 2
MV_SKIPPED: .res 2
MV_BAD:     .res 2
MV_USED:    .res 2
MV_BAD_HERE: .res 1             ; a wrong number since the last seek
MV_SOUND:   .res 1              ; the track is loaded and not started yet
MV_ZEROED_END:
MV_OFFSET:  .res 4              ; of `MV_PIC` in the `.msu`
MV_LEVEL:   .res 4              ; `BGM_NOW` of the song it stopped
MV_SONG:    .res 1              ; and the song, or $FF
MV_SEEN:    .res 1              ; `boot_frames` at the last wake
MV_NOW:     .res 1              ; and at this one
MV_BRIGHT:  .res 1              ; INIDISP once the part is up
MV_STATE:   .res 1

.segment "LOOSE_movie"

mv_zero:
    .word 0

; Movie A of `movie_table`. Carry clear if it was not played, and then
; nothing was touched. Carry set if it was: the map is back, with the screen
; off as `back_to_map` leaves it, and A is the song it stopped —its level in
; `BGM_ASK`— for `op_movie` to put on again, or $FF. With the data bank at 0.
.proc movie_play
.a8
.i16
    rep #$20
.a16
    and #$00FF
    tay
    lda #0
row:
    dey
    bmi found
    clc
    adc #MOVIE_ROW
    bra row
found:
    tax
    ldy #0
copy:
    lda f:movie_table, x
    phx
    tyx
    sta f:MV_ROW, x
    plx
    inx
    inx
    iny
    iny
    cpy #MOVIE_ROW
    bcc copy
    sep #$20
.a8
    lda #MV_NO_MSU
    sta f:MV_STATE
    jsl f:msu_data_valid_l      ; an MSU-1, and this cartridge's `.msu`
    cmp #0
    bne has
    clc
    rtl
has:
    php
    sei                         ; the line's IRQ is the movie's from here
    ; The song, if one sounds: it stops, and comes back from its start at the
    ; level it had. One a `FadeOutBGM` is still taking down is cut here and
    ; does not come back, as if the fade had ended. `song_current` is left
    ; naming it either way, as a fade that ended leaves it: a battle or an inn
    ; after the movie give back the same song they would have without it.
    lda #$FF
    sta f:MV_SONG
    lda f:MSU_PLAYING
    bne sounds
    lda music_off
    bne quiet
sounds:
    lda bgm_fade
    cmp #1
    beq stops
    lda song_current + 1
    bne stops
    lda song_current
    sta f:MV_SONG
    rep #$20
.a16
    lda f:BGM_NOW
    sta f:MV_LEVEL
    lda f:BGM_NOW + 2
    sta f:MV_LEVEL + 2
    sep #$20
.a8
stops:
    lda #0
    sta f:MSU_PLAYING
    stz MSU_CONTROL
    lda #1
    sta music_off
    lda #$FF
    ldx #SE_KOF
    jsl f:dsp_pair_l            ; the eight voices release
quiet:
    ; The screen: BG1 at eight bits and nothing else, on the movie's two
    ; tilemaps, scrolled so the picture's first row is the map's second.
    lda #$80
    sta INIDISP
    stz HDMAEN
    ; Mode 3, and nothing of the map's over the layer: no colour math, no
    ; mask on BG1. As every screen that opens over the map; its next vblank
    ; puts them back.
    jsl f:pano_mode3
    stz MOSAIC
    stz BG12NBA
    lda #>MV_MAPS
    sta BG1SC
    stz BG1HOFS
    stz BG1HOFS
    lda f:MV_SCROLL
    sta BG1VOFS
    lda f:MV_SCROLL + 1
    sta BG1VOFS
    lda #1
    sta TM
    lda #$80
    sta VMAIN
    ; The tile around the picture, which nothing else writes.
    rep #$20
.a16
    lda f:MV_BLANK
    sta VMADDL
    lda #.loword(mv_zero)
    sta A1T0L
    lda #64
    sta DAS0L
    lda #$1809                  ; to VRAM by words, the source held
    sta DMAP0
    sep #$20
.a8
    lda #^mv_zero
    sta A1B0
    lda #1
    sta MDMAEN
    ldx #MV_ZEROED_END - MV_ZEROED - 1
    lda #0
zero:
    sta f:MV_ZEROED, x
    dex
    bpl zero
    lda #$80
    sta f:MV_BRIGHT             ; off until the first picture is whole
    ; The port at the movie's entry: the tilemaps, and then the pictures.
    rep #$20
.a16
    lda f:MV_AT + 2
    tay
    lda f:MV_AT
    jsl f:msu_data_seek_l
.a8
    bcc there
    jmp leave
there:
    rep #$20
.a16
    lda #MSU_DATA
    sta A1T0L                   ; every DMA from here on is from the port:
    sta A1T7L                   ; channel 0 to VRAM, and 7, the palette's,
    lda #$2208                  ; to CGRAM, the source held in both
    sta DMAP7
    lda #MV_MAPS
    sta VMADDL
    lda #2 * $800
    sta DAS0L
    clc
    adc f:MV_AT
    sta f:MV_OFFSET
    lda f:MV_AT + 2
    adc #0
    sta f:MV_OFFSET + 2
    sep #$20
.a8
    stz A1B0
    stz A1B7
    lda #1
    sta MDMAEN
    ; The track, loaded and waiting: it starts with the first picture. One
    ; that is not on the card leaves the pictures without sound.
    rep #$20
.a16
    lda f:MV_TRACK
    beq no_track
    tay
    sep #$20
.a8
    jsr mv_audio_free
    bcs no_track
    sty MSU_TRACK               ; both bytes: the second is what opens it
    jsr mv_audio_free
    bcs no_track
    lda MSU_STATE
    and #$08                    ; not on the card
    bne no_track
    lda #MSU_VOLUME_MAX
    sta MSU_VOLUME
    lda #1
    sta f:MV_SOUND
no_track:
    rep #$20
.a16
    lda f:MV_OFF_LINE
    sta VTIMEL
    sep #$20
.a8
    lda #MV_PLAYING
    sta f:MV_STATE
    lda boot_frames
    sta f:MV_SEEN
    jsr mv_wait
    rep #$20
.a16
    lda f:MV_FIELDS
    inc a
    sta f:MV_DUE                ; the first picture, from the next line on

picture:
    rep #$20
.a16
    lda f:MV_PIC
    cmp f:MV_PICTURES
    bcc more
    jmp ends
more:
    lda f:MV_DUE
    clc
    sbc f:MV_FIELDS             ; the fields to its first part, past the next
    beq now
    sep #$20
.a8
    bmi late                    ; `sep` keeps N
    jsr mv_wait                 ; early, after a seek: the one shown stays
    bra picture
late:
    jsr mv_skip
    bra picture
now:
.a16
    lda #0
    sta f:MV_PART
part:
.a16
    ; All that can be worked out before the line comes is: the lines after it
    ; are the ones that count.
    lda f:MV_PART
    clc
    adc f:MV_BUFFER
    tax
    lda f:MV_VRAM0, x
    sta VMADDL
    lda f:MV_PART
    tax
    lda f:MV_ROWS, x
    tay
    lda f:MV_NUMBER
    sta temp                    ; the next number, where a `cmp` is short
    lda f:MV_PART
    inc a
    inc a
    sta f:MV_PART
    eor f:MV_PARTS2
    sta temp + 2                ; zero in the picture's last part
    lda f:MV_ROW_BYTES
    tax
    sep #$20
.a8
    jsr mv_line
    lda #$80
    sta INIDISP
rows:
    lda MSU_DATA                ; the row's number, high byte first. Never
    xba                         ; with sixteen bits: the second byte read
    lda MSU_DATA                ; would be `$2002`
    rep #$20
.a16
    cmp temp
    bne wrong
right:
    inc temp
    stx DAS0L
    sep #$20
.a8
    lda #1
    sta MDMAEN
    dey
    bne rows
    lda temp + 2
    bne up
    jsr mv_last
up:
    jsr mv_screen_on
    ; The screen is on: from here on a cycle costs nothing.
    lda temp + 2
    bne counted
    jsr mv_shown
counted:
    jsr mv_count
    rep #$20
.a16
    lda temp
    sta f:MV_NUMBER
    lda f:MV_PART
    cmp f:MV_PARTS2
    beq whole
    jmp part
whole:
    ; Between pictures, with the new one on the screen.
    jsr mv_advance
    sep #$20
.a8
    lda f:MV_BAD_HERE
    beq next
    jsr mv_skip                 ; the port is not where the count says
next:
    jmp picture
wrong:
.a16
    jsr mv_wrong
    bra right

ends:
.a16
    ; The last picture stays the fields any other does.
    lda f:MV_PARTS2
    lsr a
    tay
    sep #$20
.a8
last:
    jsr mv_wait
    dey
    bne last
leave:
    lda #$80
    sta INIDISP
    stz MSU_CONTROL             ; the track, if it had not ended
    lda #<IRQ_LINE
    sta VTIMEL
    lda #>IRQ_LINE
    sta VTIMEH
    lda TIMEUP
    lda #MV_DONE
    sta f:MV_STATE
    plp                         ; and the line is `irq_music`'s again
    ; The map, as after a battle without what only a battle takes: this took
    ; all of CGRAM, the tiles from word 0 on and the two tilemaps at the top.
    jsl f:scene_cgram_restore
    jsl f:big_back_far + FAST
    lda f:MV_SONG
    cmp #$FF
    beq played
    rep #$20
.a16
    lda f:MV_LEVEL
    sta f:BGM_ASK
    lda f:MV_LEVEL + 2
    sta f:BGM_ASK + 2
    sep #$20
.a8
    lda f:MV_SONG
played:
    sec
    rtl
.endproc

; Waits for the MSU-1 to be free to take a track or to have opened it, as
; `msu_wait` in bank 0, which this cannot reach. Carry set if time ran out.
; Clobbers X.
.proc mv_audio_free
.a8
.i16
    ldx #$0000
other:
    lda MSU_STATE
    and #$40
    beq ready
    inx
    cpx #MSU_WAIT
    bcc other
    sec
    rts
ready:
    clc
    rts
.endproc

; The line under the picture. If it is already past, this field's is lost:
; the count says so afterwards. Keeps X and Y.
.proc mv_line
.a8
.i16
    lda TIMEUP
sleeps:
    wai                         ; the NMI wakes it too
    lda TIMEUP
    bpl sleeps
    lda boot_frames
    sta f:MV_NOW
    rts
.endproc

; The fields the NMI counted between the last two wakes, into `MV_FIELDS`.
; Apart from `mv_line` because what comes right after a wake is a transfer
; with no line to spare. Keeps X and Y.
.proc mv_count
.a8
.i16
    lda f:MV_NOW
    sec
    sbc f:MV_SEEN
    rep #$20
.a16
    and #$00FF
    clc
    adc f:MV_FIELDS
    sta f:MV_FIELDS
    sep #$20
.a8
    lda f:MV_NOW
    sta f:MV_SEEN
    rts
.endproc

; A wake with nothing to transfer. Keeps X and Y.
.proc mv_wait
.a8
.i16
    jsr mv_line
    jmp mv_count
.endproc

; A row or a palette came with another number than its own. Keeps X and Y.
.proc mv_wrong
.a16
.i16
    lda f:MV_BAD
    inc a
    sta f:MV_BAD
    sep #$20
.a8
    lda #1
    sta f:MV_BAD_HERE
    rep #$20
.a16
    rts
.endproc

; After a picture's last rows: its palette, and the tilemap of the place just
; filled. With them the picture is the one shown, and the first one starts
; the track, so that its first sample goes with it.
.proc mv_last
.a8
.i16
    lda MSU_DATA
    xba
    lda MSU_DATA
    rep #$20
.a16
    cmp temp
    beq right
    jsr mv_wrong
right:
    inc temp
    lda #512
    sta DAS7L
    sep #$20
.a8
    stz CGADD
    lda #$80
    sta MDMAEN
    lda f:MV_BUFFER             ; 0 or 2 * MV_PARTS_MOST: the first map, or
    lsr a                       ; the one $400 words after it
    ora #>MV_MAPS
    sta BG1SC
    lda #$0F
    sta f:MV_BRIGHT
    lda f:MV_SOUND
    beq silent
    lda #1
    sta MSU_CONTROL             ; once: it ends with the pictures
    lda #0
    sta f:MV_SOUND
silent:
    rts
.endproc

; What a picture just shown leaves to note, which `mv_last` has no line for:
; the next one goes to the other place.
.proc mv_shown
.a8
.i16
    rep #$20
.a16
    lda f:MV_BUFFER
    eor #2 * MV_PARTS_MOST
    sta f:MV_BUFFER
    lda f:MV_SHOWN
    inc a
    sta f:MV_SHOWN
    sep #$20
.a8
    rts
.endproc
.assert (2 * MV_PARTS_MOST) >> 1 = >(MV_MAPS + $400) - >MV_MAPS, error, "BG1SC's bits for the second tilemap are not MV_BUFFER's"

; The screen back on, if there is a picture to show, in the horizontal
; blank: see the top. A blank already begun is let go, since there is no
; saying how much of it is left. And the lines the part took, kept if they
; are the most: the line is latched right behind the write.
.proc mv_screen_on
.a8
.i16
    lda STAT78                  ; the counters' low bytes come first
    lda f:MV_BRIGHT
in_blank:
    bit HVBJOY
    bvs in_blank
drawing:
    bit HVBJOY
    bvc drawing
    sta INIDISP
    lda SLHV
    lda OPVCT
    xba
    lda OPVCT
    and #1
    xba
    rep #$20
.a16
    sec
    sbc f:MV_OFF_LINE
    bpl same_field
    clc
    adc #MV_LINES
same_field:
    cmp f:MV_USED
    bcc not_most
    sta f:MV_USED
not_most:
    sep #$20
.a8
    rts
.endproc

; `MV_PIC` is done with, shown or not: the next one, where it is and the
; field it is due after.
.proc mv_advance
.a16
.i16
    lda f:MV_PIC
    inc a
    sta f:MV_PIC
    lda f:MV_PARTS2
    lsr a
    clc
    adc f:MV_DUE
    sta f:MV_DUE
    lda f:MV_OFFSET
    clc
    adc f:MV_STEP
    sta f:MV_OFFSET
    lda f:MV_OFFSET + 2
    adc f:MV_STEP + 2
    sta f:MV_OFFSET + 2
    lda f:MV_FIRST
    clc
    adc f:MV_NUMBERS
    sta f:MV_FIRST
    rts
.endproc

; The pictures that cannot be shown in time are let go: on to the first one
; due `MV_SEEK_FIELDS` from now or later, the port there, and a wake to
; count the fields again. If the movie ends first, nothing is sought.
.proc mv_skip
.a8
.i16
    rep #$20
.a16
one:
    jsr mv_advance
    lda f:MV_SKIPPED
    inc a
    sta f:MV_SKIPPED
    lda f:MV_PIC
    cmp f:MV_PICTURES
    bcs over
    lda f:MV_DUE
    clc
    sbc f:MV_FIELDS
    bmi one
    cmp #MV_SEEK_FIELDS
    bcc one
    lda f:MV_FIRST
    sta f:MV_NUMBER
    lda f:MV_OFFSET + 2
    tay
    lda f:MV_OFFSET
    jsl f:msu_data_seek_l       ; if time ran out, the next number says so
.a8
    lda #0
    sta f:MV_BAD_HERE
    jmp mv_wait
over:
    sep #$20
.a8
    rts
.endproc

.endif ; MOVIES
