.segment "FAR2"

; --- each map's audio package ------------------------------------------------
;
; ARAM is not enough for all the cartridge's samples —the music of the demo's
; songs is 53 KB and the sound effects maps 2 and 3 ask for, 43 and 55 more—,
; so they are uploaded per map: when one loads, the songs its pages can start
; and the sound effects they ask for, in the order they appear. It is the
; `packages` table the converter builds. The ones that do not fit do not
; play. With MSU-1, the songs that have a track are not uploaded: see
; `song_per_msu`.
;
; The music samples have a fixed number across the whole cartridge —the SRCN
; the stream already writes— and the SPC700's directory has one entry for
; each. **Sound effects do not**: they share the SE_PLACES at the end of the
; directory, from SE_FIRST on, because two that are never in the same
; package can go in the same place —see `effect_places` in
; rm2k-snes-audio—. The package lists carry them by number, `effect_place` says
; each one's place and `FAR_EFFECT_IN` which one was noted down in each place.
; An entry that is not in ARAM points to silence. `FAR_ARAM_OF` says where
; each one is, or 0, and is indexed by directory entry.
;
; **The samples of the song that is playing do not move**: the music goes on
; during the teleport's fade, and overwriting a sample that is playing would
; be noise. Everything else is rearranged again from the start of ARAM,
; skipping those. See "Each map's audio package" in
; tasks/music-through-the-spc700.md.
.pushseg
.segment "FARBSS"
FAR_ARAM_OF: .res 2 * SAMPLES_N           ; one word per sample
.popseg
.pushseg
.segment "FARBSS"
FAR_WANTS: .res SAMPLES_N           ; one byte per sample: 2 for the ones that do not move
.popseg
.pushseg
.segment "FARBSS"
APU_READY: .res $12           ; whether the driver is already running
.popseg
PKG_EXTRA   = APU_READY + $01           ; a song that goes first, or $FF
PKG_COMPACT = APU_READY + $02           ; 1 if the package is being rearranged again
                                ; from scratch, 2 if that could not make it
                                ; fit: see `package_load_done`
PKG_LENGTH  = APU_READY + $04
PKG_DEST    = APU_READY + $06
PKG_S       = APU_READY + $08           ; the sample being placed
PKG_X7      = APU_READY + $0A           ; its row in `sample_table`
PKG_A       = APU_READY + $0C           ; where placing it is tried
PKG_MAP     = APU_READY + $0E           ; the package's map, in a word since the
                                ; map index does not fit in a byte
INT_N       = APU_READY + $10           ; how many are occupied, in bytes: two for each
.pushseg
.segment "FARBSS"
PKG_PARTIAL: .res $1           ; 1 if something of the package did not fit, 2
                                ; if it all did but the songs an exit or a
                                ; separate one goes up without: see
                                ; `song_ensure` and `battle_audio_load`
.popseg
                                ; What follows is MSU_HAS
.pushseg
.segment "FARBSS"
; The uploads a teleport leaves for its fade's frozen ticks: see
; `upload_placed`.
PKG_PENDING: .res 1             ; 1 while samples marked 3 wait
; The package `package_load_done` loaded last: `song_ensure` rebuilds that
; one, which in a battle is the battle's and not `map_current`'s.
PKG_LOADED:  .res 2
PKG_TIMED:   .res 1             ; 1 if `pump` stops at PUMP_LINE, 2 at PKG_GOAL,
                                ; 3 as 1 but nothing inside the vblank
PKG_GOAL:    .res 2             ; bytes `package_settle` wants up now
PKG_DONE:    .res 2             ; and the bytes that went up since
PKG_CAP:     .res 1             ; how many triplets a block may take
PKG_CUR:     .res 1             ; the sample `pump` is on
PKG_SCAN:    .res 2             ; where it looks for the next one
PKG_OFS:     .res 2             ; how far it went into it, or $FFFF
; 1 if PKG_LOADED is in ARAM whole —nothing left out, no extra song—: the
; same package again uploads nothing. See `package_load_done`.
PKG_WHOLE:   .res 1
; 1 if the package's sound effects may wait past its load, and the package
; that left them so: see `upload_placed`.
PKG_LAZY:    .res 1
PKG_LAZY_MAP: .res 2
; 1 while `pump` uploads only the music: the entries below SE_FIRST.
PKG_MUSIC:   .res 1
.popseg
.pushseg
.segment "FARBSS"
INT_INIT: .res $100           ; what is occupied, in order: where it starts
.popseg
.pushseg
.segment "FARBSS"
INT_END: .res $100           ; and where it ends
.popseg

; Nothing in ARAM. At reset: the driver is not running yet.
.proc aram_clear
.a8
.i16
    lda #0
    sta f:APU_READY
    sta f:PKG_PARTIAL
    sta f:PKG_PENDING           ; nothing waits —the WRAM starts with garbage
    sta f:LOAD_DEFER            ; on the console and on bsnes—
    sta f:PKG_WHOLE
    sta f:PKG_LAZY
    sta f:PKG_MUSIC
    lda #$FF
    sta f:PKG_EXTRA
    rep #$20
.a16
    lda #0                      ; no battle's: see `PKG_LOADED`
    sta f:PKG_LOADED
    sep #$20
.a8
    ldx #0
other:
    lda #0
    sta f:FAR_ARAM_OF, x
    inx
    cpx #(2 * SAMPLES_N)
    bcc other
.ifdef MSU_VERSIONS
    ldx #0
no_version:
    sta f:FAR_VID, x            ; A is still 0
    inx
    cpx #SE_FIRST
    bcc no_version
    sta f:MSV_ON                ; and decided again, at the next package
.endif
    ldx #0
    lda #$FF
    bra none_more
none:
    sta f:FAR_EFFECT_IN, x      ; no sound effect noted down
    inx
none_more:
    cpx #SE_PLACES
    bcc none
    rts
.endproc

; The token: the command is already on the ports, and the driver takes it
; when it changes. The acknowledgment is awaited.
.proc apu_token
.a8
.i16
    inc token
    lda token
    sta APUIO3
wait:
    cmp APUIO3
    bne wait
    rts
.endproc

; The ARAM pointer, to PKG_DEST. With interrupts disabled: the music uses the
; same ports, and port 2 has to go back to 0 before it sends its next pair.
.proc aram_point
.a8
.i16
    php
    sei
    lda #2
    sta APUIO2
    lda f:PKG_DEST
    sta APUIO0
    lda f:PKG_DEST + 1
    sta APUIO1
    jsr apu_token
    stz APUIO2
    plp
    rts
.endproc

; One byte, the one in A, where the pointer points; the pointer advances.
.proc aram_byte
.a8
.i16
    php
    sei
    sta APUIO0
    lda #1
    sta APUIO2
    jsr apu_token
    stz APUIO2
    plp
    rts
.endproc

; One block of the sample in row PKG_X7 of `sample_table`, from its byte Y,
; to PKG_A + Y: the pointer, and then up to PKG_CAP triplets via command 3
; —at most 85: the driver's index is one byte— with interrupts disabled
; —about five milliseconds: the music is delayed, not lost—; or, when fewer
; than three bytes are left, those one at a time. Returns Y past what went
; up, and C at 1 once the sample is complete.
;
; One block per call and not the whole sample so that `package_pump` can
; stop between two of them: see there. The SPC700 receives the same
; commands in the same order either way, the pointer included before the
; 0 bytes of the end.
.proc sample_block
.a8
.i16
.ifdef MSU_VERSIONS
    jsr msv_block               ; a version goes up whole from the `.msu`
    bcc not_version
    rts
not_version:
.endif
    phy
    rep #$30
.a16
    lda f:PKG_X7
    tax
    lda f:sample_table, x
    sta comp_glyph
    lda f:sample_table + 3, x
    sta f:PKG_LENGTH
    sep #$20
.a8
    lda f:sample_table + 2, x
    sta comp_glyph + 2
    ply
.ifdef MSU_REQUIRED
    cmp #MSU_SPILL_BANK
    bne in_rom
    jsl f:msu_sample_l          ; it travels in the `.msu`: see there
    sec                         ; and goes up whole
    rts
in_rom:
.endif
    ; The pointer, to where the next triplet goes: the block does not advance
    ; it.
    rep #$20
.a16
    tya
    clc
    adc f:PKG_A
    sta f:PKG_DEST
    sty temp
    lda f:PKG_LENGTH
    sec
    sbc temp                    ; what is left
    sta temp + 2
    sep #$20
.a8
    jsr aram_point
    rep #$20
.a16
    lda temp + 2
    cmp #3
    bcs has_triplets
    jmp rest
has_triplets:
    sta WRDIVL
    sep #$20
.a8
    lda #3
    sta WRDIVB                  ; starts: the quotient takes sixteen cycles
    nop
    nop
    nop
    nop
    nop
    nop
    nop
    nop
    lda RDDIVL                  ; how many triplets are left, if they fit in a byte
    ldx RDDIVL
    cpx #85
    bcc how_many
    lda #85                     ; the driver's index is one byte
how_many:
    cmp f:PKG_CAP
    bcc capped
    lda f:PKG_CAP               ; what `package_pump` has room for
capped:
    rep #$20
.a16
    and #$00FF                  ; the count, in X
    tax
    sep #$20
.a8
    php
    sei
    sta APUIO0
    lda #3
    sta APUIO2
    inc token
    lda token
    sta APUIO3
ack_block:
    cmp APUIO3
    bne ack_block
    ; The first triplet, read beforehand; the others are read while the
    ; SPC700 stores the previous one, which is what takes longest. Never one
    ; too many: past the end of the block there may be registers that change
    ; when read.
    lda [comp_glyph], y
    sta temp
    iny
    lda [comp_glyph], y
    sta temp + 1
    iny
    lda [comp_glyph], y
    sta temp + 3
    iny
triplet:
    lda temp
    sta APUIO0
    lda temp + 1
    sta APUIO1
    lda temp + 3
    sta APUIO2
    inc token
    lda token
    sta APUIO3
    dex
    beq last
    lda [comp_glyph], y
    sta temp
    iny
    lda [comp_glyph], y
    sta temp + 1
    iny
    lda [comp_glyph], y
    sta temp + 3
    iny
    lda token
ack:
    cmp APUIO3
    bne ack
    bra triplet
last:
    lda token
ack_last:
    cmp APUIO3
    bne ack_last
    stz APUIO2
    plp
    clc                         ; there may be more: the next call says
    rts
.a16
rest:
    sep #$20
.a8
    ; What is left, 0, 1 or 2, one byte at a time: the pointer is already
    ; where it goes.
    lda temp + 2
    beq ready
    sta temp
byte:
    lda [comp_glyph], y
    iny
    jsr aram_byte
    dec temp
    bne byte
ready:
    sec                         ; complete
    rts
.endproc

; Sample PKG_S, already uploaded to PKG_A: its directory entry, with where it
; starts and where it loops.
.proc write_directory
.a8
.i16
    rep #$20
.a16
    lda f:PKG_S
    and #$00FF
    asl a
    asl a
    clc
    adc #SPC_SAMPLES_ADDR
    sta f:PKG_DEST
    sep #$20
.a8
    jsr aram_point
    lda f:PKG_A
    jsr aram_byte
    lda f:PKG_A + 1
    jsr aram_byte
    rep #$30
.a16
    lda f:PKG_X7
    tax
    lda f:sample_table + 5, x   ; the loop, from the start
    clc
    adc f:PKG_A
    sta temp
    sep #$20
.a8
    lda temp
    jsr aram_byte
    lda temp + 1
    jmp aram_byte
.endproc

; X7 of directory entry A: its row in `sample_table` times 7, in PKG_X7 and
; in X. For a music sample it is the entry itself; for a sound effect place,
; that of the effect noted down there —`FAR_EFFECT_IN`—, which goes after the
; music: SE_FIRST plus its number. That row can go past 255, so the
; arithmetic is sixteen bits.
.proc sample_row
.a8
.i16
    rep #$20
.a16
    and #$00FF
    cmp #SE_FIRST
.ifdef MSU_VERSIONS
    bcs effect
    ; The version in ARAM, if it is not the bank's: see msu_versions.s.
    tax
    lda f:FAR_VID, x
    and #$00FF
    beq bank_row
    dec a
    sta temp
    txa
    asl a
    tax
    lda f:msv_first, x
    clc
    adc temp
    bra from_music
bank_row:
    txa
    bra from_music
effect:
.else
    bcc from_music
.endif
    tax
    lda f:FAR_EFFECT_IN - SE_FIRST, x
    and #$00FF
    clc
    adc #SE_FIRST
from_music:
    sta temp
    asl a
    asl a
    asl a
    sec
    sbc temp
    sta f:PKG_X7
    tax
    sep #$20
.a8
    rts
.endproc

; Finds a place for sample A, if it is not there: the first gap from
; ARAM_DATA on that does not overwrite any of the ones that already have a
; place. If it does not fit before ARAM_END, it is not uploaded and does not
; play. **It does not upload it**: it marks it with 3 in FAR_WANTS and
; `upload_placed` uploads it, once it is known the package fits; see
; `package_load_done`.
.proc place_sample
.a8
.i16
    sta f:PKG_S
    rep #$30
.a16
    and #$00FF
    asl a
    tax
    lda f:FAR_ARAM_OF, x
    sep #$20
.a8
    beq no_is
    rts                         ; already there
no_is:
.ifdef MSU_VERSIONS
    jsr msv_take                ; this package's version: see msu_versions.s
.endif
    lda f:PKG_S
    jsr sample_row
    rep #$30
.a16
    lda f:sample_table + 3, x
    sta f:PKG_LENGTH
    jsl se_msu_length           ; or what the one in the `.msu` measures: msu_effects.s
.a16
    ; The first gap where it fits: the occupied ones are walked in order,
    ; with PKG_A at the start of the gap being looked at.
    lda #ARAM_DATA
    sta f:PKG_A
    ldx #0
gap:
    txa
    cmp f:INT_N
    bcs at_end
    lda f:INT_INIT, x
    sec
    sbc f:PKG_A                 ; how much there is before this occupied one
    bcc continues               ; it starts before: no gap
    cmp f:PKG_LENGTH
    bcs here                    ; it fits
continues:
    lda f:INT_END, x
    cmp f:PKG_A
    bcc no_advances
    sta f:PKG_A                 ; the next gap starts after it
no_advances:
    inx
    inx
    bra gap
at_end:
    lda #ARAM_END
    sec
    sbc f:PKG_A
    bcc no_enters
    cmp f:PKG_LENGTH
    bcs here
no_enters:
    sep #$20
.a8
    lda #1
    sta f:PKG_PARTIAL           ; so the next `PlayBGM` completes it
    rts                         ; does not fit: does not play
.a16
here:
    ; It fits at PKG_A, before occupied X: room is made in the list.
    stx temp
    lda f:INT_N
    tax
run:
    cpx temp
    beq ran
    dex
    dex
    lda f:INT_INIT, x
    sta f:INT_INIT + 2, x
    lda f:INT_END, x
    sta f:INT_END + 2, x
    bra run
ran:
    lda f:PKG_A
    sta f:INT_INIT, x
    clc
    adc f:PKG_LENGTH
    sta f:INT_END, x
    lda f:INT_N
    clc
    adc #2
    sta f:INT_N
    ; And where it goes is noted down, and that it still has to be uploaded.
    lda f:PKG_S
    and #$00FF
    tax
    sep #$20
.a8
    lda #3
    sta f:FAR_WANTS, x
    rep #$20
.a16
    txa
    asl a
    tax
    lda f:PKG_A
    sta f:FAR_ARAM_OF, x
    cpx #(2 * SE_FIRST)
    bcc not_effect
    lda f:PKG_LENGTH            ; which version of it: see kept_effects.s
    sta f:SE_LENGTH - 2 * SE_FIRST, x
not_effect:
    sep #$20
.a8
    rts
.endproc

; Uploads the samples `place_sample` marked with 3, each to its place, and
; writes their directory entry: `package_pump` does it, without a time limit.
;
; **Except inside a teleport's fade**, `LOAD_DEFER`: there nothing is
; uploaded here, and the samples wait, marked, for the frozen ticks that
; follow the load —`package_pump` from `fade_tick`—, which are idle CPU; the
; ones of the song the map turns on go up first, right after the load,
; when `music_start` asks `song_ensure` for them —`song_now`—. Nothing else
; can sound before the fade ends —the world is frozen, the sound effects of the map left
; behind were silenced with `se_mute`, and the song that goes on keeps its
; samples where they were—, and the fade does not end until the package is
; complete: see `package_finish`. The ARAM and the directory end up the same,
; only sooner on the wall clock. Measured on 2026-10-18, the uploads were
; most of a load's frames inside the black.
;
; **And a teleport's sound effects wait past the fade**, `PKG_LAZY`: the
; fade ends when the music is up, and the effects go up in the idle end of
; the game's ticks —`package_idle_l`—, or whole the moment one is asked for
; —`effect_now_l`, from `sound_play`—. A map is on screen for many ticks and
; plays few of its effects, if any. The case is The Frozen World's battle,
; whose every turn jumps from the command grid, map 3, to the battle, map 1,
; and back: the two packages do not fit in ARAM together in any way —not
; even with the `.msu`'s versions—, and each jump uploaded the other's
; effects whole, in the black, some 48 and 17 frames without MSU-1 and 60
; and 86 with it, for one or two effects played per turn. Measured on
; 2026-11-22: see tasks/frozen-world-every-turn-re-uploads-the-battle-screens-audio.md.
; Every package load lets go of what the previous one left waiting —see
; `package_drop`—; a `PlayBGM` that rebuilds the same package with its song
; first places its effects again and they keep waiting, and any other load
; outside a fade —the battle's, the boot's, a save's— uploads everything
; at once, as before.
.proc upload_placed
.a8
.i16
    rep #$20
.a16
    lda #0
    sta f:PKG_SCAN
    lda #$FFFF
    sta f:PKG_OFS               ; no sample half uploaded
    sep #$20
.a8
    lda #1
    sta f:PKG_PENDING
    lda f:LOAD_DEFER
    bne later
    jmp package_finish
later:
    rts
.endproc

; **A map the game lists has its sound effects up before it is shown**:
; `[sound_effects] effects_uploaded_on_entry` in the project file, which
; reaches here as `effects_on_entry`, the maps by index, and
; `EFFECTS_ON_ENTRY`, how many. Its package is not `PKG_LAZY`, so its effects
; go up as its music does, in the fade's black ticks, and what is left, all
; of it on the last black one —`package_settle`—: the entry takes as long as
; they take. What the map before left in ARAM does not go up again, as on any
; map: see kept_effects.s.
;
; It is for a map that plays its effects from its first ticks and whose
; ticks have no idle end for them to go up in: each one would wait for its
; `PlaySound` and stop the picture while it goes up —`effect_now_l`—. The
; case is A Blurred Line's race, where a crash stopped three times, some
; twenty frames each (taro, 2026-12-24). Which maps those are the game says:
; what sounds on a map's first ticks depends on too much to tell from here.
;
; C at 1 if `PKG_MAP` is one of them. A8; keeps X and Y.
.ifdef EFFECTS_ON_ENTRY
.pushseg
.segment "LOOSE_effects_on_entry"
.proc on_entry_l
.a8
.i16
    phx
    rep #$20
.a16
    ldx #0
other:
    lda f:effects_on_entry, x
    cmp f:PKG_MAP
    beq is
    inx
    inx
    cpx #(2 * EFFECTS_ON_ENTRY)
    bcc other
    clc
    bra done
is:
    sec
done:
    sep #$20                    ; does not touch C
.a8
    plx
    rtl
.endproc
.popseg
.endif

; Whatever the package still has waiting, now and whole —only its music if
; its sound effects may wait, `PKG_LAZY`—. Before anything that reads
; `FAR_ARAM_OF` of a song as "it is in the ARAM" —the end of the fade—.
.proc package_finish
.a8
.i16
    lda #0
    sta f:PKG_TIMED
    lda f:PKG_LAZY
    sta f:PKG_MUSIC
    jsl f:pump_l
    lda #0
    sta f:PKG_MUSIC
    rts
.endproc

; What the previous package left waiting is let go, not uploaded: it was
; never in ARAM, and the new one places what it wants again. Not gated on
; `PKG_PENDING`, which `pump` clears when its scan ends even if it skipped
; sound effects from the `.msu` —those go up only when asked for—.
.proc package_drop
.a8
.i16
    ldx #0
other:
    lda f:FAR_WANTS, x
    cmp #3
    bne next
    phx
    rep #$20
.a16
    txa
    asl a
    tax
    lda #0
    sta f:FAR_ARAM_OF, x
    sep #$20
.a8
    plx
next:
    inx
    cpx #SAMPLES_N
    bcc other
    lda #0
    sta f:PKG_PENDING
    rep #$20
.a16
    lda #$FFFF
    sta f:PKG_OFS
    sep #$20
.a8
    rts
.endproc

.pushseg
.segment "FAR3"
; What follows runs in the fade's frozen ticks, and lives in bank $C1
; because bank $C0, where the rest of the package is, had no room for it:
; it reaches the rest through the `_l` entries below.

; One frozen tick's worth of the package waiting: as many blocks as fit
; before PUMP_LINE —see `pump_room`—. From `fade_tick`, on every frozen tick;
; with nothing waiting it costs a comparison.
.proc package_pump
.a8
.i16
    lda f:PKG_PENDING
    bne some
    rts
some:
    lda #1
    sta f:PKG_TIMED
    jmp pump
.endproc

; On the fade's last black tick, what the ticks coming up cannot take goes
; up now, at once: the tick overruns, but it is black, as the whole load
; used to be; and so the ramp keeps its pace and the fade ends on its tick,
; with the package complete. What the ramp can take is a guess on the safe
; side, PUMP_TICK_BYTES a tick —they took some 600 in snes9x—: if it comes
; short, `package_finish` uploads the rest when the fade ends, with the map
; already lit and still.
PUMP_TICK_BYTES = 512
.proc package_settle
.a8
.i16
    lda f:PKG_PENDING
    bne some
    rts
some:
.ifdef EFFECTS_ON_ENTRY
    ; A map whose effects go up before it is shown —see `on_entry_l`—: all of
    ; it, and nothing for the ramp, whose ticks already show the map. Only
    ; such a map gets here without `PKG_LAZY`: any other load inside a fade
    ; has it.
    lda f:PKG_LAZY
    bne lazy
    sta f:PKG_TIMED             ; 0: with no limit
    jmp pump
lazy:
.endif
    jsr whole_ones
    jsr pending_bytes
    rep #$20
.a16
    lda f:PKG_GOAL
    sec
    sbc #(FADE_RAMP * PUMP_TICK_BYTES)
    bcc fits
    beq fits
    sta f:PKG_GOAL
    lda #0
    sta f:PKG_DONE
    sep #$20
.a8
    lda #2
    sta f:PKG_TIMED
    lda #1
    sta f:PKG_MUSIC
    jsr pump
    lda #0
    sta f:PKG_MUSIC
    rts
.a16
fits:
    sep #$20
.a8
    rts
.endproc

; The samples that go up whole and not block by block —sound effects from
; the `.msu`, samples spilled into it—, all of them now: one of those in a
; tick of the ramp would overrun it and hold a step of the brightness for a
; frame, which in the black does not show. The one half uploaded, if any,
; is not one of them. **Only the music's**: a teleport's sound effects wait
; past the fade, see `upload_placed`.
.proc whole_ones
.a8
.i16
    rep #$20
.a16
    ldx #0
    sep #$20
.a8
other:
    cpx #SE_FIRST
    bcc music
    rts
music:
    lda f:FAR_WANTS, x
    cmp #3
    bne next
    txa
    cmp f:PKG_CUR
    bne not_current
    rep #$20
.a16
    lda f:PKG_OFS
    cmp #$FFFF
    sep #$20
.a8
    bne next                    ; it is going up block by block
not_current:
    phx
    lda f:PKG_CUR
    pha
    txa
    sta f:PKG_CUR
    jsr pump_load
    jsl se_msu_upload           ; uploads it if it is one of those
    bcs uploaded
.ifdef MSU_REQUIRED
    rep #$20
.a16
    lda f:PKG_X7                ; its row: `se_msu_upload` clobbers X
    tax
    sep #$20
.a8
    lda f:sample_table + 2, x
    cmp #MSU_SPILL_BANK
    bne skip
    ldy #0
    jsl f:sample_block_l        ; whole, from the `.msu`
    jsl f:write_directory_l
    bra uploaded
.endif
skip:
    pla
    sta f:PKG_CUR
    plx
    bra next
uploaded:
    pla
    sta f:PKG_CUR
    plx
    lda #1
    sta f:FAR_WANTS, x
next:
    inx
    cpx #SAMPLES_N
    bcc other
    rts
.endproc

; The bytes still waiting, in PKG_GOAL: the marked samples' lengths, minus
; what the one half uploaded already took. **Only the music's**: a
; teleport's sound effects wait past the fade, see `upload_placed`.
.proc pending_bytes
.a8
.i16
    rep #$20
.a16
    lda #0
    sta f:PKG_GOAL
    sep #$20
.a8
    ldx #0
other:
    lda f:FAR_WANTS, x
    cmp #3
    bne next
    phx
    txa
    jsl f:sample_row_l
    rep #$20
.a16
    lda f:sample_table + 3, x
    clc
    adc f:PKG_GOAL
    bcc sum
    lda #$FFFF
sum:
    sta f:PKG_GOAL
    sep #$20
.a8
    plx
next:
    inx
    cpx #SE_FIRST
    bcc other
    lda f:PKG_CUR
    cmp #SE_FIRST
    bcs half_effect             ; the one half uploaded is an effect: not counted
    rep #$20
.a16
    lda f:PKG_OFS
    cmp #$FFFF
    beq done
    lda f:PKG_GOAL
    sec
    sbc f:PKG_OFS
    sta f:PKG_GOAL
done:
half_effect:
    sep #$20
.a8
    rts
.endproc

; The scan line the frozen tick's uploads stop at, so that the tick still
; ends before the vblank: past it there are the IRQ's music frame, if a block
; held it back, and the rest of the tick, and the vblank starts at 225.
PUMP_LINE = 180

; How many triplets the next block may take, in A, with Z if none: 85 when
; it is not timed, and otherwise one per scan line left before IRQ_LINE or
; PUMP_LINE, whichever comes first —a
; triplet takes a little more than a line, 85 of them some 88 lines in
; snes9x, so the last block ends a few lines past it—. Inside the vblank
; that starts the tick, the whole budget: the tick began there.
.proc pump_room
.a8
.i16
    lda f:PKG_TIMED
    bne limited
    lda #85
    rts
limited:
    cmp #2
    bne timed
    rep #$20                    ; 2: up to PKG_GOAL bytes, see `package_settle`
.a16
    lda f:PKG_DONE
    cmp f:PKG_GOAL
    sep #$20
.a8
    bcs none
    lda #85
    rts
timed:
    lda f:STAT78                ; resets the counters' flip-flop: `tl_line`
    lda f:SLHV                  ; latches them
    lda f:OPVCT
    xba
    lda f:OPVCT
    and #$01                    ; the ninth bit; the rest is open bus
    xba
    rep #$20
.a16
    cmp #225
    bcs vblank
    cmp #PUMP_LINE
    bcs none
    cmp #IRQ_LINE
    bcc before_irq
    eor #$FFFF
    sec
    adc #PUMP_LINE              ; PUMP_LINE minus the line
    bra capped
before_irq:
    ; Before the music's IRQ, only up to it: a block holds interrupts
    ; back, and an IRQ held to the block's end ran its frame past line 225
    ; on ABL's maps 3 and 9 —a tick of the ramp lasted two frames—.
    eor #$FFFF
    sec
    adc #IRQ_LINE               ; IRQ_LINE minus the line
capped:
    cmp #85
    bcc fits
    bra whole
vblank:
    ; At the end of a game's tick —3, `package_idle_l`— the vblank is the
    ; tick that overran, and then nothing; or it is still the one the tick
    ; began in, on a map with next to nothing to do, and there is a whole frame
    ; left. What tells them apart is `count_lost`'s count: one vblank since the
    ; last tick, or more. Until 2026-12-26 both were the first, which no tick
    ; was short enough to show: thirty-six lines, on A Blurred Line's map 311, and
    ; with one less its sound effects waited for ever, and the page that
    ; plays one uploaded it whole, in three frames.
    sep #$20
.a8
    lda f:PKG_TIMED
    cmp #3
    bne its_own
    lda f:boot_frames
    sec
    sbc f:nmi_seen
    dec a
    bne none
its_own:
    rep #$20
.a16
whole:
    lda #85
fits:
    sep #$20
.a8
    cmp #0                      ; Z for the caller: the `cmp #85` set it
    rts
none:
    sep #$20
.a8
    lda #0
    rts
.endproc

; The marked samples, in directory order and block by block, while
; `pump_room` gives room. `PKG_SCAN` is where the search for the next one
; goes on and `PKG_OFS` how far the one in progress went; each one that is
; complete gets its directory entry and goes from 3 to 1. Samples spilled
; into the `.msu` go up whole, as before; its sound effects too when the pump
; is not timed, and in pieces when it is —`se_msu_chunk`—, so the idle end
; of a tick takes them as it takes the cartridge's.
.proc pump
.a8
.i16
    lda f:PKG_PENDING
    bne next
    rts
next:
    rep #$20
.a16
    lda f:PKG_OFS
    cmp #$FFFF
    sep #$20
.a8
    beq scan
    lda f:PKG_MUSIC             ; one is half uploaded: on with it, unless
    beq block                   ; only the music goes and it is an effect
    lda f:PKG_CUR
    cmp #SE_FIRST
    bcc block
    rts
scan:
    rep #$20
.a16
    lda f:PKG_SCAN
    tax
    sep #$20
.a8
find:
    cpx #SAMPLES_N
    bcs all_done
    lda f:FAR_WANTS, x
    cmp #3
    beq found
other:
    inx
    bra find
all_done:
    lda #0
    sta f:PKG_PENDING
    rts
found:
    ; The sound effects wait if only the music goes —the scan goes in
    ; directory order, so the music is all behind it—. See `upload_placed`.
    cpx #SE_FIRST
    bcc not_effect
    lda f:PKG_MUSIC
    beq not_effect
    rts
not_effect:
    jsr pump_room
    bne room
    rts
room:
    txa
    sta f:PKG_CUR
    rep #$20
.a16
    inx
    txa
    sta f:PKG_SCAN
    sep #$20
.a8
    jsr pump_load
    lda f:PKG_TIMED
    bne by_pieces               ; timed, a `.msu` effect goes up in pieces too
    jsl se_msu_upload           ; a sound effect from the `.msu`: see msu_effects.s
    bcs complete
by_pieces:
    rep #$20
.a16
    lda #0
    sta f:PKG_OFS
    sep #$20
.a8
block:
    jsr pump_room
    bne block_room
    rts
block_room:
    sta f:PKG_CAP
    jsr pump_load
    rep #$20
.a16
    lda f:PKG_OFS
    tay
    sep #$20
.a8
    jsl se_msu_chunk            ; a piece of a `.msu` effect, if it is one
    bcc from_rom
    pha
    jsr pump_count
    pla
    bne complete                ; goombario: pull-branch: A is `se_msu_chunk`'s answer, 1 if the effect is whole with its directory entry
    jmp next
from_rom:
    jsl f:sample_block_l
    bcs whole
    jsr pump_count
    jmp next
whole:
    jsr pump_count
    jsl f:write_directory_l
complete:
    rep #$20
.a16
    lda #$FFFF
    sta f:PKG_OFS
    lda f:PKG_CUR
    and #$00FF
    tax
    sep #$20
.a8
    lda #1
    sta f:FAR_WANTS, x          ; up, and with its entry
    jmp next
.endproc

; After a block: Y, how far the sample went, into PKG_OFS, and what the
; block took into PKG_DONE.
.proc pump_count
.a8
.i16
    rep #$20
.a16
    tya
    sec
    sbc f:PKG_OFS
    clc
    adc f:PKG_DONE
    sta f:PKG_DONE
    tya
    sta f:PKG_OFS
    sep #$20
.a8
    rts
.endproc

; PKG_S, PKG_A and PKG_X7 of `PKG_CUR`, the sample `pump` is on. Again on
; every block and not kept from the last one: between two frozen ticks
; nothing promises that nobody else used them.
.proc pump_load
.a8
.i16
    lda f:PKG_CUR
    sta f:PKG_S
    rep #$20
.a16
    and #$00FF
    asl a
    tax
    lda f:FAR_ARAM_OF, x
    sta f:PKG_A
    sep #$20
.a8
    lda f:PKG_S
    jsl f:sample_row_l
    rts
.endproc

; `package_pump` and `package_finish` from `fade_tick`; the second one
; when the fade ends, which is also when a load stops deferring: see
; `LOAD_DEFER`. The first one gets the fade's tick in A, and on the last
; black one settles first: see `package_settle`. Keep A.
.proc package_pump_l
.a8
.i16
    pha
    jsl f:load_poll_end         ; the load's counted ticks: see `LOAD_POLL`
    lda 1, s
    cmp #(FADE_TOTAL - FADE_RAMP - 1)
    beq last_black
    sec
    jsr tail_pump               ; first what the screen needs: see there
    jsr package_pump
    pla
    rtl
last_black:
    clc
    jsr tail_pump               ; the whole tail, before the ramp shows it
    jsr package_settle
    jsr package_pump
    pla
    rtl
.endproc

.proc package_finish_l
.a8
.i16
    pha
    jsl f:load_poll_end         ; the load's counted ticks: see `LOAD_POLL`
    clc
    jsr tail_pump
    lda #0
    sta f:LOAD_DEFER
    sta f:PKG_TIMED             ; `package_finish`, from this bank
    lda f:PKG_LAZY
    sta f:PKG_MUSIC             ; a teleport's sound effects wait
    jsr pump
    lda #0
    sta f:PKG_MUSIC
    pla
    rtl
.endproc

; The marked samples of song A that are still waiting, now, each whole:
; what `song_ensure` asks for before turning a song on. Keeps A; clobbers
; `temp`.
.proc song_now
.a8
.i16
    pha
    lda f:PKG_PENDING
    beq none
    lda 1, s
    jsl f:song_list_l
other:
    lda f:song_samples, x
    cmp #$FF
    beq none
    phx
    rep #$20
.a16
    and #$00FF
    tax
    sep #$20
.a8
    lda f:FAR_WANTS, x
    cmp #3
    bne next
    txa
    jsr upload_one
next:
    plx
    inx
    bra other
none:
    pla
    rtl
.endproc

; The sample of the effect on row X of `sound_table`, if a teleport's
; package left it waiting, uploaded whole now: `sound_play` asks before
; starting it, with interrupts still on —each block holds them back, so
; the music's IRQ waits for one block and not for the whole sample—. It is
; the moment a waiting effect costs: a few frames with the music going on,
; and only for the effects that play. See `upload_placed`. Returns C at 1 if
; the sample is in ARAM and is the package's: one that is only kept from
; another —see kept_effects.s— is not to play. A8, clobbered; keeps X and Y.
.proc effect_now_l
.a8
.i16
    phx
    phy
    lda f:sound_table, x        ; its sample
    rep #$20
.a16
    and #$00FF
    tax
    sep #$20
.a8
    lda f:FAR_WANTS, x
    cmp #3
    bne ready
    phx
    txa
    jsr upload_one
    plx
    lda #1                      ; as it left it in `FAR_WANTS`
ready:
    cmp #0
    clc
    beq no                      ; the package does not carry it
    rep #$20
.a16
    txa
    asl a
    tax
    lda f:FAR_ARAM_OF, x        ; or it did not fit, or never arrived
    cmp #1                      ; C at 1 if it is not zero
    sep #$20
.a8
no:
    ply
    plx
    rtl
.endproc

; At the end of each of the game's ticks, from the main loop: the package's
; waiting sound effects, block by block, in what is left of the frame
; before PUMP_LINE —`PKG_TIMED` 3—. Inside a fade, the fade's own ticks do
; it, `package_pump_l`. With nothing waiting it costs a comparison. See
; `upload_placed`.
.proc package_idle_l
.a8
.i16
    lda f:PKG_PENDING
    beq none
    lda f:fade
    bne none
    lda #3
    sta f:PKG_TIMED
    jsr pump
none:
    rtl
.endproc

; Entry A, marked with 3, uploaded whole now, with its directory entry. If
; `pump` had it half uploaded, it goes on from there.
.proc upload_one
.a8
.i16
    pha                         ; the entry
    lda f:PKG_CUR
    pha                         ; and the one `pump` is on, put back below
    lda 2, s
    sta f:PKG_CUR
    jsr pump_load
    lda #85
    sta f:PKG_CAP
    lda 2, s
    cmp 1, s
    bne from_start
    rep #$20
.a16
    lda f:PKG_OFS
    tay
    cmp #$FFFF
    sep #$20
.a8
    beq from_start
half:
    jsl f:load_poll_if
    jsl se_msu_chunk            ; the rest of a `.msu` effect, if it is one
    bcc more
    cmp #0                      ; 1 once it is whole
    beq half
    bra complete
from_start:
    jsl se_msu_upload
    bcs complete
    ldy #0
more:
    jsl f:load_poll_if          ; a load's song, in the fade's black ticks
    jsl f:sample_block_l
    bcc more
    jsl f:write_directory_l
complete:
    lda f:PKG_CUR
    rep #$20
.a16
    and #$00FF
    tax
    sep #$20
.a8
    lda #1
    sta f:FAR_WANTS, x
    pla
    cmp f:PKG_CUR
    beq was_half
    sta f:PKG_CUR
    pla
    rts
was_half:
    pla
    rep #$20
.a16
    lda #$FFFF                  ; it was the one `pump` had half uploaded
    sta f:PKG_OFS
    sep #$20
.a8
    rts
.endproc

; `pump` for `package_finish`, which lives in bank $C0.
.proc pump_l
.a8
.i16
    jsr pump
    rtl
.endproc
.popseg

; `sample_row`, `sample_block` and `write_directory` for the code in bank
; $C1 above.
.proc sample_row_l
.a8
.i16
    jsr sample_row
    rtl
.endproc

.proc sample_block_l
.a8
.i16
    jsr sample_block
    rtl
.endproc

.proc write_directory_l
.a8
.i16
    jsr write_directory
    rtl
.endproc

.proc song_list_l
.a8
.i16
    jsr song_list
    rtl
.endproc

; The samples of song A: X at the start of its list in `song_samples`.
.proc song_list
.a8
.i16
    rep #$20
.a16
    and #$00FF
    asl a
    tax
    lda f:song_samples, x
    tax
    sep #$20
.a8
    rts
.endproc

; Places the samples of song A.
.proc place_song
.a8
.i16
    jsr song_list
other:
    lda f:song_samples, x
    cmp #$FF
    beq ready
    phx
    jsr place_sample
    plx
    inx
    bra other
ready:
    rts
.endproc

; C at 1 if song A will play through the MSU-1 and not through the SPC700:
; there is an MSU-1, the song has a track and that track was never missing.
; Those are samples the package does not upload, because with a track the
; SPC700 does not play the music —see `music_start`—: the load is shorter and
; ARAM is left for the sound effects. Without MSU-1 it always answers no, and
; the package is the usual one.
;
; **Counting on the track is a bet**, because the ROM does not know whether it
; is on the card until it asks for it. If it is missing, `msu_start` sets
; its bit in MSU_MISSING and `music_start` falls back to `song_ensure`, which
; sees the samples not uploaded and rebuilds the package with the song first:
; that time it freezes for however long the upload takes, and from then on
; this song is no longer skipped. For the same reason, the extra song of
; `package_load_done` does not go through here: it is the one being asked for.
;
; Saves A, X and Y: the package loops carry the index in X and `mark_song`
; the mark in Y.
.proc song_per_msu
.a8
.i16
    pha
.ifdef MSU_VERSIONS
    lda f:MSV_ON                ; no tracks: see msu_versions.s
    cmp #1
    beq no
.endif
    lda f:MSU_HAS
    beq no
    lda 1, s
    cmp #SONG_TOTAL
    bcs no
    phx
    phy
    rep #$20
.a16
    and #$00FF
    tax
    sep #$20
.a8
    lda f:song_msu, x
    cmp #$FF
    beq no_xy                   ; it has no track
    rep #$20
.a16
    txa
    lsr a
    lsr a
    lsr a
    tax                         ; its byte in MSU_MISSING
    lda 5, s                    ; the song, behind Y and X
    and #$0007
    tay                         ; and its bit
    sep #$20
.a8
    lda f:MSU_MISSING, x
run:
    dey
    bmi ran
    lsr a
    bra run
ran:
    and #1
    bne no_xy                   ; the track was missing: it plays through the SPC700
    ply
    plx
    pla
    sec
    rts
no_xy:
    ply
    plx
no:
    pla
    clc
    rts
.endproc

; `mark_song` and `place_song` for the songs in the package list, which
; skip the ones that will play through the MSU-1.
.proc mark_package_song
.a8
.i16
    jsr song_per_msu
    bcs ready
    jmp mark_song
ready:
    rts
.endproc

.proc place_package_song
.a8
.i16
    jsr song_per_msu
    bcs ready
    jmp place_song
ready:
    rts
.endproc

; Silences the sound effects that are playing: their samples are about to
; move.
.proc se_mute
.a8
.i16
    php
    sei
    lda #0
    sta f:SE_FRAMES
    sta f:SE_FRAMES + 1
    sta f:SE_PENDING
    sta f:SE_LOWER
    sta f:SE2_FRAMES
    sta f:SE2_FRAMES + 1
    sta f:SE2_PENDING
    sta f:SE2_LOWER
    lda #1
    sta f:SE_RETURN             ; the music gets its voices back
    sta f:SE2_RETURN
    jsl se_extras_mute          ; and those of voices 0 to 5, in the same KOF
    ora #(SE_BIT | SE2_BIT)
    ldx #SE_KOF
    jsl f:dsp_pair_l
    plp
    rts
.endproc

; The package of `map_current`: see above. PKG_EXTRA is a song that goes
; before the map's —the one a `PlayBGM` asks for and was not there—, or $FF.
;
; The map comes from `map_current` and not from A since the index is sixteen
; bits: the three callers passed `map_current` in A, so no case was lost and
; the caller does not have to remember the width.
.proc package_load
.a8
.i16
    rep #$20
.a16
    lda map_current
    sta f:PKG_MAP
    sep #$20
.a8
    jmp package_load_done
.endproc

; And the package whose index is already written in `PKG_MAP`, which is how
; the battle comes in: its package is not any map's —it goes after all of
; them, see `BA_PACKAGE`— so it cannot come from `map_current`.
;
; It exists because there was a bug here that no git conflict flagged: when
; the index became sixteen bits, `package_load` stopped reading the package
; from A to read it from `map_current`, and `battle_audio_load` —which came
; from the other branch— kept passing it in A. The two branches merged clean
; because they touched different lines, and from then on the battle loaded
; the map's package: the battle song played with six samples not uploaded and
; the hit missed with sample 0. The two audio tests in `test_battle.py`
; caught it.
.proc package_load_done
.a8
.i16
    lda f:APU_READY
    bne ready_apu
    rts                         ; at reset, before the driver runs
ready_apu:
    ; **The package that is already in ARAM, whole, uploads nothing**: a
    ; teleport within the same map. The rest of this would upload nothing
    ; either, only take its time.
    ; Not with an extra song, which has to go first, nor after a package
    ; left something out: see `PKG_WHOLE`.
    lda f:PKG_WHOLE
    beq load
    lda f:PKG_EXTRA
    cmp #$FF
    bne load
    rep #$20
.a16
    lda f:PKG_MAP
    cmp f:PKG_LOADED
    sep #$20
.a8
    bne load
    rts
load:
    lda #0
    sta f:PKG_WHOLE
    ; What the previous one left waiting is let go: it was never in ARAM.
    ; See `package_drop`.
    jsr package_drop
    ; Its sound effects may wait if it is a teleport's, or the same package
    ; again while it is so: see `upload_placed`.
    lda f:LOAD_DEFER
    bne lazy
    lda f:PKG_LAZY
    beq lazy_set
    rep #$20
.a16
    lda f:PKG_MAP
    cmp f:PKG_LAZY_MAP
    sep #$20
.a8
    beq lazy
    lda #0
    bra lazy_set
lazy:
.ifdef EFFECTS_ON_ENTRY
    ; Unless the game says this map's go up before it is shown: see
    ; `on_entry_l`.
    jsl on_entry_l
    lda #0
    bcs lazy_set
.endif
    lda #1
lazy_set:
    sta f:PKG_LAZY
    rep #$20
.a16
    lda f:PKG_MAP
    sta f:PKG_LAZY_MAP
    sta f:PKG_LOADED
    sep #$20
.a8
    lda #0
    sta f:PKG_PARTIAL
    sta f:PKG_COMPACT
    jsr se_mute
.ifdef MSU_VERSIONS
    jsr msv_prepare             ; before the sound effects: it may turn them off
.endif
    jsl se_msu_prepare          ; whether the effects are the `.msu`'s
    ; The effects that are there are kept, and the ones this package wants
    ; are its again below: see kept_effects.s.
    lda #0
    sta f:KEPT_FIT
    ldx #0
clear:
    lda #0
    sta f:FAR_WANTS, x
    inx
    cpx #SAMPLES_N
    bcc clear
    ; The ones of the song playing do not move: 2.
    lda music_off
    bne no_fixed
    lda song_current
    cmp #SONG_TOTAL
    bcs no_fixed
    ldy #2
    jsr mark_song
no_fixed:
    ; The ones the package wants: 1, if they were not already 2. The extra's
    ; **even if it has a track**: if it is asked for, it is because it will
    ; play through the SPC700. The ones of the package's songs, not if they
    ; will play through the MSU-1: see `song_per_msu`.
    lda f:PKG_EXTRA
    cmp #$FF
    beq no_extra
    ldy #1
    jsr mark_song
no_extra:
    ; An exit song that its `PlayBGM` asks for goes alone: nothing else of the
    ; package stays. See `exit_extra`.
    jsr exit_extra
    bcc with_package
    jmp marked
with_package:
    ; A separate song that its `PlayBGM` asks for goes with the package's
    ; sound effects and without the other songs: see `extra_separate`.
    jsr package_list
    jsr extra_separate
    bcc songs_q
skip_q:
    lda f:packages, x
    cmp #$FF
    beq effects_q
    inx
    bra skip_q
songs_q:
    lda f:packages, x
    cmp #$FF
    beq effects_q
    phx
    ldy #1
    jsr mark_package_song
    plx
    inx
    bra songs_q
effects_q:
    inx
other_q:
    lda f:packages, x
    cmp #$FF
    beq exit_q
    phx
    jsr record_effect           ; from the sound effect's number to its place
    jsl f:kept_take_l           ; and if another version is there, it goes
    ldy #1
    jsr mark_sample
    plx
    inx
    bra other_q
exit_q:
    ; If what is marked so far —the song playing, the extra, the package's
    ; songs and its sound effects— does not fit in ARAM even empty,
    ; rebuilding from scratch cannot complete the package: it would only
    ; upload again, somewhere else, what was already there. 2 says so to
    ; `placed`, which then rebuilds only if one of the songs was left out.
    ; It is measured here, before the exit songs are marked, because those
    ; do not have to fit: see `from_exit`. The game's case is the `PlayBGM` of
    ; TF3_1_awe on map 3, which uploaded again what was there and more than
    ; doubled the time the picture stayed frozen and the music silent: see
    ; `test_a_song_that_cannot_fit_with_the_package_goes_into_the_gaps`, in
    ; the test game, whose flautist does the same in its shed.
    jsr wanted_fits
    bcs fits_q
    lda #2
    sta f:PKG_COMPACT
    sta f:KEPT_FIT
fits_q:
    ; And the exit songs, which are wanted anyway: if they were already there,
    ; they stay. With a separate song, not.
    jsr extra_separate
    bcs marked
    inx
other_s:
    lda f:packages, x
    cmp #$FF
    beq marked
    phx
    ldy #1
    jsr mark_package_song
    plx
    inx
    bra other_s
marked:
    ; The ones nobody wants are forgotten, and with the ones left the list of
    ; what is occupied is built, in order: it is where `place_sample` looks
    ; for the gaps.
    rep #$20
.a16
    lda #0
    sta f:INT_N
    sep #$20
.a8
    ldx #0
forget:
    lda f:FAR_WANTS, x
    phx
    rep #$20
.a16
    pha
    txa
    asl a
    tax
    pla
    and #$00FF
    bne wants
    cpx #(2 * SE_FIRST)
    bcs wants                   ; an effect is kept: see kept_effects.s
    sta f:FAR_ARAM_OF, x        ; nobody wants it: out
    bra next
wants:
    lda f:FAR_ARAM_OF, x
    beq next                    ; wanted but not there: the next step uploads it
.ifdef MSU_VERSIONS
    ; There, but another package's version: out, as if nobody wanted it,
    ; and placed again with this one's.
    txa
    lsr a
    sep #$20
.a8
    jsr msv_stale
    rep #$20
.a16
    bcc same_version
    lda #0
    sta f:FAR_ARAM_OF, x
    bra next
same_version:
    lda f:FAR_ARAM_OF, x
.endif
    sta f:PKG_A
    txa
    lsr a
    sep #$20
.a8
    cmp #SE_FIRST
    bcs effect_there
    jsr sample_row
    rep #$20
.a16
    lda f:sample_table + 3, x
    bra measured
effect_there:
    rep #$20
.a16
    and #$00FF
    asl a
    tax
    lda f:SE_LENGTH - 2 * SE_FIRST, x   ; as it went up: see kept_effects.s
measured:
    sta f:PKG_LENGTH
    jsr sorted_interval
next:
    sep #$20
.a8
    plx
    inx
    cpx #SAMPLES_N
    bcc forget
    ; And the missing ones are placed, in order of priority: the extra song,
    ; the map's songs and its sound effects.
    lda f:PKG_EXTRA
    cmp #$FF
    beq no_extra2
    jsr place_song
no_extra2:
    jsr exit_extra
    bcc with_package2
    jmp placed
with_package2:
    jsr package_list
    jsr extra_separate
    bcc songs
skip:
    lda f:packages, x
    cmp #$FF
    beq effects
    inx
    bra skip
songs:
    lda f:packages, x
    cmp #$FF
    beq effects
    phx
    jsr place_package_song
    plx
    inx
    bra songs
effects:
    ; A song that did not fit, with a package that cannot fit whole: the
    ; rebuild does help, because it places the songs first and does not
    ; leave them out for a gap.
    lda f:PKG_PARTIAL
    beq songs_in
    lda f:PKG_COMPACT
    cmp #2
    bne songs_in
    lda #0
    sta f:PKG_COMPACT
songs_in:
    inx
other_effect:
    lda f:packages, x
    cmp #$FF
    beq from_exit
    phx
    jsr record_effect           ; already noted down: it only gives the place
    jsr place_sample
    plx
    inx
    bra other_effect
from_exit:
    ; The exit songs, after everything and **if there is room**: not fitting
    ; does not leave the package incomplete —their `PlayBGM` is not needed to
    ; complete it, nor to rebuild everything from scratch—, because their
    ; `PlayBGM` uploads them on their own. That is why PKG_PARTIAL is saved
    ; and restored around this. With a separate song none is uploaded.
    jsr extra_separate
    bcs placed
    inx
    lda f:PKG_PARTIAL
    pha
exit_other:
    lda f:packages, x
    cmp #$FF
    beq exit_set
    phx
    jsr place_package_song
    plx
    inx
    bra exit_other
exit_set:
    lda f:PKG_PARTIAL
    beq exits_in
    jsl f:kept_go_l             ; not for what is kept: that goes first
    bcc exits_in
    pla
    jmp marked
exits_in:
    pla
    sta f:PKG_PARTIAL
placed:
    ; What did not fit may fit without the effects that are kept.
    lda f:PKG_PARTIAL
    beq kept_stays
    jsl f:kept_go_l
    bcc kept_stays
    jmp marked
kept_stays:
    ; **If something did not fit, everything is placed again from scratch**,
    ; except the samples of the song playing, and only then uploaded. The
    ; ones the package wants and were already there stay where they were,
    ; which is what makes a map change that shares samples with the previous
    ; one cheap; but with the per-package budget each one fills almost all of
    ; ARAM, and those gaps were enough to leave out samples of a package that
    ; fits on its own: coming back from a battle, or from one map to another
    ; with the music silenced. That is why where each one goes is decided
    ; first and the upload is done at the end: redoing the whole upload would
    ; cost twice the frames. **Not when it cannot help** —PKG_COMPACT at 2,
    ; see `exit_q`—: the missing sound effects wait for the next `PlayBGM`.
    lda f:PKG_PARTIAL
    beq upload
    lda f:PKG_COMPACT
    bne upload                  ; 1: already redone, it is the song playing;
                                ; 2: it would not fit even so
    lda #1
    sta f:PKG_COMPACT
    lda #0
    sta f:PKG_PARTIAL
    ldx #0
compact:
    lda f:FAR_WANTS, x
    cmp #2
    beq still                   ; the ones of the song playing do not move
    cmp #0
    beq still                   ; and the ones nobody wants were already forgotten
    lda #1
    sta f:FAR_WANTS, x
    phx
    rep #$20
.a16
    txa
    asl a
    tax
    lda #0
    sta f:FAR_ARAM_OF, x
    sep #$20
.a8
    plx
still:
    inx
    cpx #SAMPLES_N
    bcc compact
    jmp marked
upload:
    jsr upload_placed
    ; With an exit song uploaded alone, the rest of the package was let go:
    ; if the page does not leave the map, the next `PlayBGM` completes it. The
    ; same with a separate song, which goes up without the other songs.
    jsr exit_extra
    bcs partial
    jsr extra_separate
    bcc ready
partial:
    lda f:PKG_PARTIAL
    bne left_out                ; and something did not fit besides
    lda #2                      ; on purpose: see `battle_audio_load`
    sta f:PKG_PARTIAL
left_out:
    rts
ready:
    ; Whole, if nothing was left out and no extra song went first: the same
    ; package again has nothing to upload.
    lda f:PKG_PARTIAL
    bne not_whole
    lda f:PKG_EXTRA
    cmp #$FF
    bne not_whole
    lda #1
    sta f:PKG_WHOLE
not_whole:
    rts
.endproc

; C at 1 if PKG_EXTRA is one of the exit songs of PKG_MAP's package: the
; third list in `packages`. They are the ones the map starts only to leave
; —see `exit_songs` in rm2k-snes-audio's cartridge.rs—, and the game's case is
; `lufsorr` on map 3: it plays after the sequence of sound effects, so it has
; no reason to fit alongside them, and the converter gives it the rate of a
; song on its own. When its `PlayBGM` asks for it and it is not there, it is
; uploaded **alone**, letting go of the rest, and not the whole package with
; it first: that would not fit, and rebuilding it from scratch would be
; uploading the whole ARAM.
.proc exit_extra
.a8
.i16
    phy
    ldy #2
    jsr extra_in_list
    ply                         ; C survives the `ply`
    rts
.endproc

; C at 1 if PKG_EXTRA is one of the separate songs of PKG_MAP's package: the
; fourth list in `packages`. They are the ones in `[music] apart_themes` of
; the project file, and the game's case is `vswar` on 38 and 47: it plays in
; a scene, never at the same time as the map's other songs, and with them it
; did not fit at the rate it has on its own. When its `PlayBGM` asks for it
; and it is not there, it is uploaded **with the package's sound effects**
; —which can play in the meantime: the chests in the dump on 38—, and the
; other songs are let go until the next `PlayBGM`, as with an exit one. The
; converter counts on that: a separate song has to fit with those sound
; effects.
.proc extra_separate
.a8
.i16
    phy
    ldy #3
    jsr extra_in_list
    ply
    rts
.endproc

; C at 1 if PKG_EXTRA is in list Y of PKG_MAP's package: 2 the exit songs, 3
; the separate ones. Saves X, which is the index of the loops in
; `package_load_done`: `extra_separate` is asked in the middle of them. C
; survives the `plx`.
.proc extra_in_list
.a8
.i16
    phx
    lda f:PKG_EXTRA
    cmp #$FF
    beq no
    jsr package_list
jump:
    dey
    bmi look
other:
    lda f:packages, x
    inx
    cmp #$FF
    bne other
    bra jump
look:
    lda f:packages, x
    cmp #$FF
    beq no
    cmp f:PKG_EXTRA
    beq if
    inx
    bra look
if:
    plx
    sec
    rts
no:
    plx
    clc
    rts
.endproc

; X at the start of the list of PKG_MAP's package.
.proc package_list
.a8
.i16
    rep #$20
.a16
    lda f:PKG_MAP
    asl a
    tax
    lda f:packages, x
    tax
    sep #$20
.a8
    rts
.endproc

; Sound effect number A, noted down in its directory place: returns with the
; place in A, which is what `mark_sample` and `place_sample` use. If
; another sound effect was noted down there, that one is forgotten —its
; FAR_ARAM_OF to 0—, so its ARAM is freed and the new one is uploaded: with
; `se_mute` nothing is playing anymore. It is called with each sound effect
; of the package when marking and again when placing, and the second time
; changes nothing. Does not touch Y.
.proc record_effect
.a8
.i16
    pha
    rep #$20
.a16
    and #$00FF
    tax
    sep #$20
.a8
    lda f:effect_place, x
    rep #$20
.a16
    and #$00FF
    tax                         ; the place, from zero
    sep #$20
.a8
    pla
    cmp f:FAR_EFFECT_IN, x
    beq recorded
    sta f:FAR_EFFECT_IN, x
    rep #$20
.a16
    txa
    clc
    adc #SE_FIRST
    asl a
    tax
    lda #0
    sta f:FAR_ARAM_OF, x        ; the one that was there goes
    txa
    lsr a                       ; X was the entry times two
    sep #$20
.a8
    rts
recorded:
    txa
    clc
    adc #SE_FIRST
    rts
.endproc

; Sample A, marked with Y in FAR_WANTS if it did not have something higher.
.proc mark_sample
.a8
.i16
    rep #$20
.a16
    and #$00FF
    tax
    sep #$20
.a8
    tya
    cmp f:FAR_WANTS, x
    bcc ready
    sta f:FAR_WANTS, x
ready:
    rts
.endproc

; The samples of song A, marked with Y.
.proc mark_song
.a8
.i16
    phy
    jsr song_list
    ply
other:
    lda f:song_samples, x
    cmp #$FF
    beq ready
    phx
    jsr mark_sample
    plx
    inx
    bra other
ready:
    rts
.endproc

; C at 1 if the samples marked in FAR_WANTS, added up, fit between ARAM_DATA
; and ARAM_END: with the lengths `place_sample` gives them. What is left is
; carried on the stack, counting down, so a sum past sixteen bits is a
; borrow and not a wrap. Saves X, which is the index of the loops in
; `package_load_done`.
.proc wanted_fits
.a8
.i16
    phx
    rep #$20
.a16
    lda #(ARAM_END - ARAM_DATA)
    pha
    sep #$20
.a8
    ldx #0
other:
    lda f:FAR_WANTS, x
    beq next
    phx
    txa
    sta f:PKG_S
    jsr sample_row
    rep #$20
.a16
    lda f:sample_table + 3, x
    sta f:PKG_LENGTH
    jsl se_msu_length           ; PKG_S is what it reads
.a16
    lda 3, s                    ; what is left, behind X
    sec
    sbc f:PKG_LENGTH
    bcc over
    sta 3, s
    sep #$20
.a8
    plx
next:
    inx
    cpx #SAMPLES_N
    bcc other
    rep #$20
.a16
    pla
    sep #$20
.a8
    plx
    sec
    rts
.a16
over:
    pla                         ; the index
    pla                         ; and what was left
    sep #$20
.a8
    plx
    clc
    rts
.endproc

; Adds the interval [PKG_A, PKG_A + PKG_LENGTH) to the list of what is
; occupied, in order. 16-bit A.
.proc sorted_interval
.a16
.i16
    ldx #0
seek:
    txa
    cmp f:INT_N
    bcs place
    lda f:INT_INIT, x
    cmp f:PKG_A
    bcs place                   ; this one starts later: it goes in front
    inx
    inx
    bra seek
place:
    stx temp
    lda f:INT_N
    tax
run:
    cpx temp
    beq ran
    dex
    dex
    lda f:INT_INIT, x
    sta f:INT_INIT + 2, x
    lda f:INT_END, x
    sta f:INT_END + 2, x
    bra run
ran:
    lda f:PKG_A
    sta f:INT_INIT, x
    clc
    adc f:PKG_LENGTH
    sta f:INT_END, x
    lda f:INT_N
    clc
    adc #2
    sta f:INT_N
    rts
.endproc

; Before starting song A: if it is missing any sample, the music is silenced,
; everything is let go and the map's package is rebuilt with it first. It
; happens with a `PlayBGM` of a song the map did not bring —the title's, or
; one from a common event— and it freezes the picture for however long the
; upload takes.
;
; And the same if the map's package **was left incomplete**, even if the song
; is missing nothing. It happens when entering a map with another's song
; playing: its samples do not move —see `package_load_done`— and what does
; not fit beside them is the last part of the package, the sound effects. A
; `PlayBGM` starts the song from zero and silences what was playing, so it is
; the first moment those samples can be let go: the package is loaded again
; with this song first, and only what was missing is uploaded.
;
; The game's case is the passage from map 2 to 3. What plays on map 2 is not
; a song of its own but `escape_newyork`, which comes from the opening on
; map 1; the elevator page jumps to 3 with it playing, and map 3 arrives
; without most of its sound effects. Right after, the same page starts
; TF3_1_awe, which is in no package: it goes up first, and what is still
; missing, because TF3 and the package do not fit together, waits for the
; `PlayBGM` of evilrhys, which completes it. None of the sound effects left
; out is asked for before that one.
.proc song_ensure
.a8
.i16
    sta temp + 1
    lda f:APU_READY
    beq ready
    lda temp + 1
    cmp #SONG_TOTAL
    bcs ready
    ; Its samples that a teleport's package left waiting go up now, before
    ; it sounds: see `upload_placed`. `song_now` clobbers `temp`.
    pha
    jsl f:song_now
    pla
    sta temp + 1
    lda f:PKG_PARTIAL
    bne missing                 ; even if the song is missing nothing
    lda temp + 1                ; the song: `song_list` reads it from A
    jsr song_list
look:
    lda f:song_samples, x
    cmp #$FF
    beq ready                   ; they are all there
    phx
    rep #$20
.a16
    and #$00FF
    asl a
    tax
    lda f:FAR_ARAM_OF, x
    plx
    cmp #0                      ; **Z here is set by `plx`, not by the `lda`**:
                                ; PLX leaves N and Z of the value it pulls from
                                ; the stack, which is the list index and is
                                ; never zero. Without this `cmp` the answer was
                                ; always "they are all there" and the title
                                ; song played against a directory of silences.
                                ; It is sixteen bits, like the address: the
                                ; same care `op_sound` takes with `xba`.
    sep #$20
.a8
    beq missing
    inx
    bra look
missing:
    jsl f:music_mute            ; all voices release
    lda temp + 1
    sta f:PKG_EXTRA
    pha
    ; The package loaded last, which in a battle is the battle's: a troop
    ; page's song, or a victory's other than the battle's, goes up with its
    ; sound effects, and not with the map's. Until 2026-10-19 it rebuilt the
    ; map's, and the battle went on without its sound effects.
    rep #$20
.a16
    lda f:PKG_LOADED
    cmp #BA_PACKAGE
    bne of_the_map
    sta f:PKG_MAP
    sep #$20
.a8
    jsr package_load_done
    bra loaded
of_the_map:
.a16
    sep #$20
.a8
    jsr package_load
loaded:
    pla
    jsl f:song_now              ; inside a fade the package left it waiting
    lda #$FF
    sta f:PKG_EXTRA
ready:
    rts
.endproc

; The battle's song in A, as `bgm_level_battle_in` gave it: it goes first in
; the battle's package —`PKG_EXTRA`— unless it is the database's, which the
; package already brings, is silence, or will play through the MSU-1. A
; `ChangeSystemBGM`'s song is a separate one of the package —see
; `extra_separate`—, so it goes up with the battle's sound effects and
; without the database's songs, which it plays instead of. Keeps A;
; `battle_extra_clear` puts PKG_EXTRA back to $FF once the package is up.
.proc battle_extra_l
.a8
.i16
    cmp #BA_SONG
    beq ready
extra_other:
    cmp #SONG_TOTAL
    bcs ready                   ; $FF, or one the cartridge does not carry
    jsr song_per_msu
    bcs ready
    sta f:PKG_EXTRA
ready:
    rtl
.endproc

; The same for the Game Over screen's song, against the database's: see
; `game_over_audio` in bgm_level.s. Keeps A.
.proc game_over_extra_l
.a8
.i16
    cmp #SONG_GAME_OVER
    bne battle_extra_l::extra_other
    rtl
.endproc

; And back to no extra song, once the battle's package is up.
.proc battle_extra_clear
.a8
.i16
    lda #$FF
    sta f:PKG_EXTRA
    rtl
.endproc

; The four ways in from bank 0, which reaches this bank only with `jsl`.
; Inside, the four are still called with `jsr`.
.proc aram_clear_l
.a8
.i16
    jsr aram_clear
    rtl
.endproc

.proc package_load_l
.a8
.i16
    jsr package_load
    rtl
.endproc

.proc package_load_done_l
.a8
.i16
    jsr package_load_done
    rtl
.endproc

.proc song_ensure_l
.a8
.i16
    jsr song_ensure
    rtl
.endproc
