.segment "FAR"

; --- sound effects with MSU-1 --------------------------------------------------
;
; With MSU-1 the song plays from its track and the SPC700 plays no music, so
; the sound effects can have what used to be the music's. There are two
; things, and **without MSU-1 neither of them does anything**: `MSU_HAS` at
; zero turns both off, and what is left is the usual —voices 7 and 6, the ROM's
; sound effects—.
;
; **Voices 0 to 5.** While the SPC700 plays no music —there is MSU-1 and
; `music_off` is set: a track plays, or nothing—, a sound effect that
; does not fit in 7 or in 6 takes one of those, and a new copy of a sound
; still playing takes another voice instead of cutting it: `se_msu_choose`.
; In RM2k sound effects add up: `evilrhys`'s scene on map 3 has a moment
; with three at once, and the opening's rain overlaps itself. Their state
; lives in `EX_*` (far_ram.s), smaller than that of 7 and 6: instead of the
; copy of the `sound_table` row, its index, and the interrupt reads it when
; starting it.
;
; If a song starts playing through the SPC700 while a sound effect plays on
; one of those —a missing track, or a `PlayBGM` of a song with no track—,
; **the sound effect goes on**: what the music writes to that voice stays in
; MUS_SHADOW and is not sent (`dsp_music`), and when the sound effect ends it
; is given back from there (`se_extras_before`). It is the same as what happens
; with 7 and 6, only the shadow is the music's and not one of its own: there
; was no RAM for six more.
;
; **The quality sound effects from the `.msu`.** If the `.msu` is this
; cartridge's —the signature, `msu_data_valid`—, each package's sound effects
; are uploaded to ARAM from there and not from ROM: whole, and each at the rate
; the package leaves it now that the music takes no room —not one rate for the
; whole package: see `rates_per_package` in rm2k-snes-audio's effects.rs—. Each
; package has its version of each sound effect —the rate depends on how heavy
; the package is, see
; rm2k-snes/rm2k-snes-audio/src/msu.rs— and the ROM does not keep which version was
; left in ARAM, so **on every package they are all uploaded again**, even if they
; were already there. Each sound's pitch comes from `se_msu_pitches`, which the
; converter builds per package, and not from `sound_table`. With another
; `.msu`, or without one, everything comes from ROM as always.
;
; It lives in bank 1 because bank 0 has no room: it is reached with `jsl`,
; and what is read or written goes with `f:`, so the data bank does not
; matter. What runs inside `irq_music` —`se_extras_before` and
; `se_extras_after`— does not use `temp`, for the same reason
; `sound_effects.s` does not.

EX_VOICES = 6                   ; from 0 to 5
.assert SE_BIT = $80 && SE2_BIT = $40, error, "the usual sound effect voices are no longer 7 and 6"

; The bit of each voice, and that of the voice of each DSP register: that of
; voices 0 to 5 on their registers 0 to 7 and zero on the rest, so that
; `dsp_music` asks with a single `and`.
ex_bit:
    .byte $01, $02, $04, $08, $10, $20
ex_register_bit:
.repeat 128, r
  .if (r >> 4) < EX_VOICES && (r & $0F) < 8
    .byte 1 << (r >> 4)
  .else
    .byte 0
  .endif
.endrepeat

; All at zero, on reset: far RAM starts with garbage on bsnes.
.proc se_extras_clear
.a8
.i16
    ldx #0
    lda #0
other:
    sta f:EX_FRAMES, x
    inx
    cpx #(EX_END - EX_FRAMES)
    bcc other
    rtl
.endproc

; C at 1 if voices 0 to 5 belong to the sound effects: there is MSU-1 and the
; SPC700 plays no music.
.proc ex_allowed
.a8
.i16
    lda f:MSU_HAS
    beq no
    lda f:music_off
    beq no
    sec
    rts
no:
    clc
    rts
.endproc

; The sample of the sound effect on the voice whose double X carries, in A.
; Clobbers X.
.proc ex_srcn
.a8
.i16
    rep #$20
.a16
    lda f:EX_IDX, x
    pha
    asl a
    asl a
    asl a
    sec
    sbc 1, s                    ; times seven
    tax
    pla
    sep #$20
.a8
    lda f:sound_table, x
    rts
.endproc

; The sound effect of index A, sixteen bits, to voice Y. Returns with 8-bit A.
.proc ex_take
.a16
.i16
    pha
    tya
    asl a
    tax
    pla
    sta f:EX_IDX, x
    sep #$20
.a8
    tyx
    lda f:ex_bit, x
    pha
    ora f:EX_PEND
    sta f:EX_PEND
    lda 1, s
    ora f:EX_BUSY
    sta f:EX_BUSY
    ; If it was being given back, not anymore: it goes straight to the new
    ; sound effect.
    pla
    eor #$FF
    and f:EX_RETURN
    sta f:EX_RETURN
    rts
.endproc

; For `sound_play`, with interrupts disabled: the voice of the sound effect
; of index A —sixteen bits— and row X, while voices 0 to 5 belong to the
; sound effects. A free one —7, 6, and then 0 to 5—, and only if all eight are
; busy, the one with the fewest frames left; a pending one counts as having
; them all, since nothing of it has sounded yet. **The same sample takes
; another voice like any other sound effect**: in RM2k copies of the same
; sound add up, and the opening's rain —five seconds, triggered again every
; four— used to start again on the voice of the one still playing and cut
; off its last second; taro heard it. Until 2026-10-11 it did that, here and
; with 7 and 6; without MSU-1 `sound_play` too gives a copy a free voice
; first, since 2026-10-20.
;
; C at 0 if voices 0 to 5 are not the sound effects', and `sound_play` picks
; between 7 and 6 as always. C at 1 if it chose: with Z at 1 it already took
; one of 0 to 5 (`ex_take`), and with Z at 0 it is 7 or 6, with Y at 0 or at
; SE2_OFS, for `sound_play` to copy the pending one. Returns with 8-bit A and
; X as it came.
;
; Free means nothing pending, playing or being given back: the frames come
; from the WAV's length, so a whole sound effect frees its voice when it ends.
; The DSP's ENDX would say it as well, but the driver only writes to the DSP.
.proc se_msu_choose
.a16
.i16
    phx
    pha                         ; [index][row]
    sep #$20
.a8
    jsr ex_allowed
    bcs allowed
    rep #$20
.a16
    pla
    plx
    sep #$20
.a8
    clc
    rtl
allowed:
    ; The candidate in temp + 2: 7, 6, or 0 to 5. Its frames in temp.
    lda #7
    sta temp + 2
    lda f:SE_FRAMES
    ora f:SE_FRAMES + 1
    ora f:SE_PENDING
    ora f:SE_RETURN
    bne no_7
    jmp chose
no_7:
    lda #6
    sta temp + 2
    lda f:SE2_FRAMES
    ora f:SE2_FRAMES + 1
    ora f:SE2_PENDING
    ora f:SE2_RETURN
    bne no_6
    jmp chose
no_6:
    ldy #0
free:
    tyx
    lda f:ex_bit, x
    and f:EX_BUSY
    bne busy
    sty temp + 2
    jmp chose
busy:
    iny
    cpy #EX_VOICES
    bcc free
    ; All eight busy: the one that ends first.
    lda #7
    sta temp + 2
    rep #$20
.a16
    lda #$FFFF
    sta temp
    sep #$20
.a8
    lda f:SE_PENDING
    bne look_6
    rep #$20
.a16
    lda f:SE_FRAMES
    sta temp
    sep #$20
.a8
look_6:
    lda f:SE2_PENDING
    bne look_extras
    rep #$20
.a16
    lda f:SE2_FRAMES
    cmp temp
    sep #$20                    ; does not touch C
.a8
    bcs look_extras
    sta temp                    ; the low half: the high one goes below
    xba
    sta temp + 1
    lda #6
    sta temp + 2
look_extras:
    ldy #0
extra:
    tyx
    lda f:ex_bit, x
    and f:EX_PEND
    bne next
    rep #$20
.a16
    tya
    asl a
    tax
    lda f:EX_FRAMES, x
    cmp temp
    bcs next_a16
    sta temp
    sep #$20
.a8
    sty temp + 2
    bra next
.a16
next_a16:
    sep #$20
.a8
next:
    iny
    cpy #EX_VOICES
    bcc extra
chose:
    lda temp + 2
    cmp #6
    bcc extra_voice
    ldy #0
    cmp #7
    beq seven_or_six
    ldy #SE2_OFS
seven_or_six:
    rep #$20
.a16
    pla
    plx
    sep #$20
.a8
    lda #1                      ; Z at 0: 7 or 6
    sec
    rtl
extra_voice:
    rep #$20
.a16
    and #$00FF
    tay
    pla
    jsr ex_take
.a8
    plx
    lda #0                      ; Z at 1: it already took it
    sec
    rtl
.endproc

; The pitch of the sound of index A —sixteen bits— with the `.msu` version of
; the package that is in ARAM, or 0 if its sound effect is not from that package. Z
; according to the pitch. Clobbers X.
;
; The package's list is pairs sorted by index and terminated with $FFFF, the
; index in `se_msu_sounds` and its pitch at the same place of
; `se_msu_pitches`, only with the sounds whose sound effect is from there: see
; `msu` in rm2k-snes-audio's cartridge.rs. It is walked whole at most
; —a few dozen pairs—, and since they are sorted, it stops on going past; the
; $FFFF stops it too, because no index gets there.
.proc msu_pitch
.a16
.i16
    pha                         ; the index being searched for
    lda f:PKG_MAP
    asl a
    tax
    lda f:se_msu_pitch_pkg, x
    tax
seek:
    lda f:se_msu_sounds, x      ; the pair's index
    cmp 1, s
    beq is
    bcs no_is                   ; already went past: it is not from this package
    inx
    inx
    bra seek
is:
    pla
    ; The `lda` goes after the `pla`, which leaves Z from the index: the caller
    ; looks at Z of the pitch.
    lda f:se_msu_pitches, x
    rts
no_is:
    pla
    lda #0
    rts
.endproc

; For `sound_play`, after copying the pending one of the voice whose offset
; X carries: with the `.msu` sound effects, the pitch of its version. A
; carries the index, sixteen bits. Returns with 8-bit A.
.proc se_msu_pitch_set
.a16
.i16
    phx
    pha                         ; [index][offset]
    sep #$20
.a8
    lda f:MSU_SE
    cmp #1
    rep #$20
.a16
    bne ready
    lda 1, s
    jsr msu_pitch
    beq ready
    tay
    lda 3, s
    tax
    tya
    sta f:SE_NEW + 1, x         ; the low pitch and the high one
ready:
    pla
    plx
    sep #$20
.a8
    rtl
.endproc

; --- inside `irq_music` -------------------------------------------------------

; Before the music: the voices whose sound effect ended on the previous frame
; go back to it. KOF as the music had it, except whatever is still busy, and
; their eight registers from MUS_SHADOW, which is what the stream wrote to
; them in the meantime.
.proc se_extras_before
.a8
.i16
    lda f:EX_RETURN
    bne has
    rtl
has:
    eor #$FF
    and f:EX_BUSY
    sta f:EX_BUSY
    jsl se_kof_music_l
    ldx #SE_KOF
    jsl dsp_pair_l
    ldy #0
voice:
    tyx
    lda f:ex_bit, x
    and f:EX_RETURN
    beq continues
    tya
    asl a
    asl a
    asl a
    asl a
    rep #$20
.a16
    and #$00FF
    tax                         ; its first register
    sep #$20
.a8
register:
    lda f:MUS_SHADOW, x
    jsl dsp_pair_l
    inx
    txa
    and #$07
    bne register
continues:
    iny
    cpy #EX_VOICES
    bcc voice
    lda #0
    sta f:EX_RETURN
    rtl
.endproc

; After the music: start the pending ones, and count the ones playing and
; turn off the ones ending. Returns with A holding the bits of the voices to
; key on: `se_after` does the key-on, once for all of them.
;
; **A single KOF for the ones ending, and after the ones starting**: each KOF
; overwrites the previous one, and if two land before the DSP reads it, the
; first one never existed. The one starting writes the music's without the
; busy voices; if the one ending wrote first, its own would be lost, and a
; looping ROM sound effect would keep playing.
.proc se_extras_after
.a8
.i16
    lda f:EX_BUSY
    bne has
    rtl                         ; A at zero: nothing to key on
has:
    lda f:EX_PEND
    pha                         ; [the ones starting]
    beq count_all
    lda #0
    sta f:EX_PEND
    jsl se_kof_music_l
    ldx #SE_KOF
    jsl dsp_pair_l
    ldy #0
start:
    tyx
    lda f:ex_bit, x
    and 1, s
    beq no_starts
    jsr ex_start
no_starts:
    iny
    cpy #EX_VOICES
    bcc start
    lda #1
    sta f:SE_LOWER              ; the next frame the key-on is lowered
count_all:
    lda #0
    pha                         ; [the ones ending][the ones starting]
    ldy #0
count_up:
    tyx
    lda f:ex_bit, x
    and 2, s
    bne continues               ; just started: counted from the next one
    rep #$20
.a16
    tya
    asl a
    tax
    lda f:EX_FRAMES, x
    beq nothing
    dec a
    sta f:EX_FRAMES, x
    bne nothing
    sep #$20
.a8
    tyx
    lda f:ex_bit, x
    ora 1, s
    sta 1, s
    bra continues
.a16
nothing:
    sep #$20
.a8
continues:
    iny
    cpy #EX_VOICES
    bcc count_up
    pla                         ; the ones ending
    beq none                    ; goombario: pull-branch: none ending
    pha
    ora f:EX_RETURN
    sta f:EX_RETURN
    jsl se_kof_music_l
    ora 1, s
    ldx #SE_KOF
    jsl dsp_pair_l
    pla
none:
    pla                         ; the ones starting: the key-on
    rtl
.endproc

; Starts the sound effect of voice Y: its sample, its pitch, its volume and
; the envelope, and its frames. Does not touch Y.
.proc ex_start
.a8
.i16
    phy
    rep #$20
.a16
    tya
    asl a
    tax
    lda f:EX_IDX, x
    pha                         ; [index][voice]
    asl a
    asl a
    asl a
    sec
    sbc 1, s
    tax                         ; its row
    sep #$20
.a8
    lda f:MSU_SE
    cmp #1
    rep #$20
.a16
    bne from_table
    lda 1, s
    phx
    jsr msu_pitch
    plx
    cmp #0                      ; `plx` leaves Z from X, not from the pitch
    bne got_it
from_table:
    lda f:sound_table + 1, x
got_it:
    sta 1, s                    ; [pitch][voice]
    lda f:sound_table + 5, x
    pha                         ; [frames][pitch][voice]
    sep #$20
.a8
    lda f:sound_table + 0, x    ; SRCN
    pha
    lda f:sound_table + 3, x    ; VOLL
    pha
    lda f:sound_table + 4, x    ; VOLR
    pha                         ; [volr][voll][srcn][frames][pitch][voice]
    lda 8, s                    ; the voice
    asl a
    asl a
    asl a
    asl a
    rep #$20
.a16
    and #$00FF
    tax                         ; its first register
    sep #$20
.a8
    pla
    inx
    jsl dsp_pair_l              ; VOLR
    dex
    pla
    jsl dsp_pair_l              ; VOLL
    inx
    inx
    inx
    lda 5, s
    jsl dsp_pair_l              ; the high pitch
    dex
    lda 4, s
    jsl dsp_pair_l              ; and the low
    inx
    inx
    pla
    jsl dsp_pair_l              ; SRCN
    inx
    lda #$FF                    ; ADSR on, attack and decay at maximum
    jsl dsp_pair_l
    inx
    lda #$E0                    ; sustain at maximum and no release
    jsl dsp_pair_l
    lda 5, s                    ; the voice, behind [frames][pitch]
    asl a
    rep #$20
.a16
    and #$00FF
    tax
    pla
    sta f:EX_FRAMES, x
    pla                         ; the pitch
    sep #$20
.a8
    ply
    rts
.endproc

; --- the `.msu` sound effects, when loading the package --------------------------

; At the start of each package: if it is not known yet, whether the `.msu` is
; this cartridge's —once per power-on: the file does not change—; and if it
; is, the sound effects are all forgotten, so that the package uploads them again
; with its version. See above.
.proc se_msu_prepare
.a8
.i16
    lda f:MSU_SE
    bne looked
    jsr msu_data_valid
    cmp #1
    beq valid
    lda #2
valid:
    sta f:MSU_SE
looked:
    cmp #1
    bne ready
    ldx #(2 * SE_FIRST)
    lda #0
forget:
    cpx #(2 * SAMPLES_N)
    bcs forgotten
    sta f:FAR_ARAM_OF, x
    inx
    bra forget
forgotten:
    lda #$FF                    ; the stream, nowhere: the first one seeks
    sta f:MSU_SE_NEXT
    sta f:MSU_SE_NEXT + 1
    sta f:MSU_SE_NEXT + 2
ready:
    rtl
.endproc

; A row of a package's sound effects is a word in each of three tables: where
; the sound effect is in the `.msu`, its low word in `se_msu_at` and its high
; one in `se_msu_high`, and how long it is, in `se_msu_sizes`. `msu` in
; rm2k-snes-audio's cartridge.rs writes them, and says why three.

; The row of sound effect number A in PKG_MAP's package, in X, an index for
; the three, and C at 1; C at 0 if the package does not carry it. Each package has one row per
; sound effect in its list in `packages`, in the same order. Does not touch Y.
.proc se_msu_row
.a8
.i16
    phy
    pha                         ; [sound effect number]
    rep #$20
.a16
    lda f:PKG_MAP
    asl a
    tax
    lda f:packages, x           ; like `package_list`
    tax
    sep #$20
.a8
songs:
    lda f:packages, x
    inx
    cmp #$FF
    bne songs
    ldy #0                      ; the row, a word at a time
effects:
    lda f:packages, x
    cmp #$FF
    beq no
    cmp 1, s
    beq if
    inx
    iny
    iny
    bra effects
if:
    rep #$20
.a16
    lda f:PKG_MAP
    asl a
    tax
    tya
    clc
    adc f:se_msu_pkg, x
    tax
    sep #$20
.a8
    pla
    ply
    sec
    rts
no:
    pla
    ply
    clc
    rts
.endproc

; For `place_sample`, with 16-bit A: if sample PKG_S is a sound effect
; that is going to come from the `.msu`, PKG_LENGTH is its size there.
.proc se_msu_length
.a16
.i16
    sep #$20
.a8
    lda f:MSU_SE
    cmp #1
    bne no
    lda f:PKG_S
    cmp #SE_FIRST
    bcc no
    jsr place_effect
    jsr se_msu_row
    bcc no
    rep #$20
.a16
    lda f:se_msu_sizes, x
    sta f:PKG_LENGTH
    rtl
no:
    rep #$20
.a16
    rtl
.endproc

; For `upload_placed`: if sample PKG_S is a sound effect that is going to
; come from the `.msu`, uploads it from there to PKG_A and writes its
; directory entry, and returns with C at 1. If not, C at 0 and the ROM
; uploads it.
;
; A package's sound effects are in the `.msu` one after the other, in the order
; they are uploaded, so a seek is done only if the stream was not already
; left where it goes: once per package. Seeking costs Mednafen one or two
; frames; see `msu_data_seek`. If the seek does not arrive in time, the
; sound effect is not uploaded and does not play —its place stays reserved
; all the same—: the ROM has no way to fall back to its own version, which
; has another pitch.
.proc se_msu_upload
.a8
.i16
.ifdef MSU_VERSIONS
    jsl f:msv_whole_l           ; a music entry's version: see msu_versions.s
    bcc not_version
    rtl
not_version:
.endif
    lda f:MSU_SE
    cmp #1
    bne no
    lda f:PKG_S
    cmp #SE_FIRST
    bcc no
    jsr place_effect
    jsr se_msu_row
    bcs has
no:
    clc
    rtl
has:
    lda f:se_msu_at, x
    cmp f:MSU_SE_NEXT
    bne seek
    lda f:se_msu_at + 1, x
    cmp f:MSU_SE_NEXT + 1
    bne seek
    lda f:se_msu_high, x
    cmp f:MSU_SE_NEXT + 2
    beq in_place
seek:
    phx
    rep #$20
.a16
    lda f:se_msu_high, x
    tay
    lda f:se_msu_at, x
    jsr msu_data_seek           ; returns with 8-bit A
.a8
    plx
    bcc in_place
    lda #$FF
    sta f:MSU_SE_NEXT
    sta f:MSU_SE_NEXT + 1
    sta f:MSU_SE_NEXT + 2
    rep #$20
.a16
    lda f:PKG_S
    and #$00FF
    asl a
    tax
    lda #0
    sta f:FAR_ARAM_OF, x
    sep #$20
.a8
    sec
    rtl
in_place:
    rep #$20
.a16
    lda f:se_msu_sizes, x
    sta f:PKG_LENGTH
    clc
    adc f:se_msu_at, x
    sta f:MSU_SE_NEXT           ; where it will be left
    sep #$20
.a8
    lda f:se_msu_high, x
    adc #0
    sta f:MSU_SE_NEXT + 2
    phx
    jsr msu_a_aram
    plx
    jsr msu_directory
    sec
    rtl
.endproc

; PKG_LENGTH bytes of the `.msu` stream to ARAM, from PKG_A. It is
; `upload_sample` with another source: in triplets through the driver's
; command 3, in batches of up to 85 with interrupts disabled, and whatever is
; left one byte at a time. The next triplet is read while the SPC700 stores
; the previous one.
.proc msu_a_aram
.a8
.i16
    ldy #0                      ; what has been uploaded
::msu_a_aram_y:                 ; or from Y on, a piece: see `se_msu_chunk`
suite:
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
    cmp #3
    bcs has_triplets
    jmp rest
has_triplets:
    ldx #85                     ; the driver's index is one byte
    cmp #255
    bcs how_many
    ldx #0
divide_it:
    cmp #3
    bcc how_many
    sbc #3                      ; C set by the `cmp`
    inx
    bra divide_it
how_many:
    sep #$20
.a8
    jsr msu_point
    php
    sei
    txa
    sta f:APUIO0
    lda #3
    sta f:APUIO2
    inc token
    lda token
    sta f:APUIO3
ack_block:
    cmp f:APUIO3
    bne ack_block
    lda f:MSU_DATA
    sta temp
    lda f:MSU_DATA
    sta temp + 1
    lda f:MSU_DATA
    sta temp + 3
triplet:
    lda temp
    sta f:APUIO0
    lda temp + 1
    sta f:APUIO1
    lda temp + 3
    sta f:APUIO2
    inc token
    lda token
    sta f:APUIO3
    iny
    iny
    iny
    dex
    beq last
    lda f:MSU_DATA
    sta temp
    lda f:MSU_DATA
    sta temp + 1
    lda f:MSU_DATA
    sta temp + 3
    lda token
ack:
    cmp f:APUIO3
    bne ack
    bra triplet
last:
    lda token
ack_last:
    cmp f:APUIO3
    bne ack_last
    lda #0
    sta f:APUIO2
    plp
    jmp suite
.a16
rest:
    sep #$20
.a8
    ; What is left, 0, 1 or 2, one byte at a time: the pointer is already
    ; where it goes.
    sta temp
    cmp #0                      ; `sta` does not touch Z, and a sound effect is nine
                                ; bytes per block: it is almost always zero
    beq ready
    jsr msu_point
byte:
    lda f:MSU_DATA
    jsr msu_byte
    dec temp
    bne byte
ready:
    rts
.endproc

.ifdef MSU_VERSIONS
; For msu_versions.s, which lives in `FAR2`.
.proc msu_a_aram_l
.a8
.i16
    jsr msu_a_aram
    rtl
.endproc
.endif

; For `upload_sample`, in a cartridge that needs the MSU-1: its sample is in
; the `.msu` —the bank in `comp_glyph + 2` is `MSU_SPILL_BANK`, and the
; address is its unit: see `lz2_msu` in decompress.s—, and goes to ARAM the
; way the `.msu`'s sound effects go, from PKG_A and PKG_LENGTH bytes long.
.ifdef MSU_REQUIRED
.proc msu_sample_l
.a8
.i16
    lda #$FF                    ; see `lz2_msu`
    sta f:MSU_SE_NEXT
    sta f:MSU_SE_NEXT + 1
    sta f:MSU_SE_NEXT + 2
    ldx comp_glyph
    jsr msu_spill_seek
    jsr msu_a_aram
    rtl
.endproc
.endif

; The number of the sound effect noted in directory entry A, which is a sound
; effect place —SE_FIRST or above—, in A: see `FAR_EFFECT_IN`. Clobbers X.
.proc place_effect
.a8
.i16
    rep #$20
.a16
    and #$00FF
    tax
    sep #$20
.a8
    lda f:FAR_EFFECT_IN - SE_FIRST, x
    rts
.endproc

; For a timed `pump`: the next piece of sample PKG_S, if it is a sound effect
; that comes from the `.msu`, from offset Y and up to PKG_CAP triplets, so
; that a tick's idle end can take it the way it takes the cartridge's
; samples, block by block. Returns C clear if it is not one —the ROM uploads
; it—; C set if it is, with Y how far it went and A 1 if it is whole, its
; directory entry written, or 0 if there is more. Each piece seeks only if
; the stream was not left where it goes: between two ticks another reader
; may have moved it. A seek that does not arrive in time leaves it out, as
; in `se_msu_upload`, and answers whole.
.pushseg
.segment "FARBSS"
MSU_CHUNK: .res 3               ; where in the `.msu` this piece starts
.popseg
.proc se_msu_chunk
.a8
.i16
    lda f:MSU_SE
    cmp #1
    bne no
    lda f:PKG_S
    cmp #SE_FIRST
    bcc no
    phy
    jsr place_effect
    jsr se_msu_row              ; X, its row; does not touch Y
    ply
    bcs has
no:
    clc
    rtl
has:
    rep #$20
.a16
    tya
    clc
    adc f:se_msu_at, x
    sta f:MSU_CHUNK
    sep #$20
.a8
    lda f:se_msu_high, x
    adc #0
    sta f:MSU_CHUNK + 2
    cmp f:MSU_SE_NEXT + 2
    bne seek
    rep #$20
.a16
    lda f:MSU_CHUNK
    cmp f:MSU_SE_NEXT
    sep #$20
.a8
    beq in_place
seek:
    phx
    phy
    lda f:MSU_CHUNK + 2
    rep #$20
.a16
    and #$00FF
    tay
    lda f:MSU_CHUNK
    jsr msu_data_seek           ; returns with 8-bit A; clobbers X
.a8
    ply
    plx
    bcc in_place
    lda #$FF
    sta f:MSU_SE_NEXT
    sta f:MSU_SE_NEXT + 1
    sta f:MSU_SE_NEXT + 2
    rep #$20
.a16
    lda f:PKG_S
    and #$00FF
    asl a
    tax
    lda #0
    sta f:FAR_ARAM_OF, x
    sep #$20
.a8
    lda #1
    sec
    rtl
in_place:
    ; This piece ends PKG_CAP triplets ahead, or at the sample's end.
    rep #$20
.a16
    lda f:PKG_CAP
    and #$00FF
    sta f:PKG_LENGTH
    asl a
    clc
    adc f:PKG_LENGTH            ; three bytes a triplet
    sty temp
    clc
    adc temp
    cmp f:se_msu_sizes, x
    bcc short
    lda f:se_msu_sizes, x
short:
    sta f:PKG_LENGTH
    clc
    adc f:se_msu_at, x
    sta f:MSU_SE_NEXT           ; where it will be left
    sep #$20
.a8
    lda f:se_msu_high, x
    adc #0
    sta f:MSU_SE_NEXT + 2
    phx
    jsr msu_a_aram_y            ; from Y to PKG_LENGTH
    plx
    rep #$20
.a16
    lda f:PKG_LENGTH
    tay
    cmp f:se_msu_sizes, x
    sep #$20
.a8
    bcc more
    phy
    jsr msu_directory
    ply
    lda #1
    sec
    rtl
more:
    lda #0
    sec
    rtl
.endproc

; The directory entry of sample PKG_S, already uploaded to PKG_A: the loop
; point is its start, since a sound effect goes whole. Until 2026-12-07 the
; row carried it —always 0— and this added it.
.proc msu_directory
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
    lda f:PKG_A
    sta temp
    sep #$20
.a8
    jsr msu_point
    lda f:PKG_A
    jsr msu_byte
    lda f:PKG_A + 1
    jsr msu_byte
    lda temp
    jsr msu_byte
    lda temp + 1
    jmp msu_byte
.endproc

; `aram_point`, `aram_byte` and `apu_token`, with the ports through `f:`.
.proc msu_point
.a8
.i16
    php
    sei
    lda #2
    sta f:APUIO2
    lda f:PKG_DEST
    sta f:APUIO0
    lda f:PKG_DEST + 1
    sta f:APUIO1
    jsr msu_token
    lda #0
    sta f:APUIO2
    plp
    rts
.endproc

.proc msu_byte
.a8
.i16
    php
    sei
    sta f:APUIO0
    lda #1
    sta f:APUIO2
    jsr msu_token
    lda #0
    sta f:APUIO2
    plp
    rts
.endproc

.proc msu_token
.a8
.i16
    inc token
    lda token
    sta f:APUIO3
wait:
    cmp f:APUIO3
    bne wait
    rts
.endproc

; For `se_mute`, with interrupts disabled: nothing pending or playing on
; voices 0 to 5, and on the next frame the music gets them back. Returns with
; A holding their bits, for `se_mute`'s KOF.
.proc se_extras_mute
.a8
.i16
    lda #0
    sta f:EX_PEND
    ldx #0
frames:
    sta f:EX_FRAMES, x
    inx
    cpx #(2 * EX_VOICES)
    bcc frames
    lda f:EX_BUSY
    ora f:EX_RETURN
    sta f:EX_RETURN
    rtl
.endproc
