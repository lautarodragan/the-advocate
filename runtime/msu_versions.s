; --- each package's own samples, from the `.msu` ----------------------------
;
; With `[music] samples_per_package_in_msu` the converter writes, for every
; audio package, its own version of its music's samples into the `.msu`, at
; the rate the package's ARAM allows —see versions.rs in rm2k-snes-audio—,
; and these tables: `msv_first` and `msv_factor` in musicdata.inc, and
; `msv_pkg` and `msv_list` with the `.msu`'s. Without the key none of this is
; assembled, and the ROM is byte for byte the one it always was.
;
; **The directory numbers do not change**: the streams still write the
; bank's SRCN. What changes is which version of each entry is in the ARAM
; —`FAR_VID`, 0 for the bank's, which comes from the ROM—, and with it the
; rate: `sample_row` gives the version's row in `sample_table`, so the
; lengths and loops the package code already reads are the version's, and
; the music's IRQ multiplies every pitch it writes by the version's factor
; over the bank's rate —`msv_pitch_l`—. A song that goes on playing through
; a door keeps its samples, its versions and so its pitch.
;
; **Only with this cartridge's `.msu` and no tracks**: `msv_prepare` decides
; it once, at the first package, asking the MSU-1 for track MSV_PROBE. With
; the tracks there the songs play from them as always, the sound effects go
; up from the `.msu` at their own rates as always, and the bank stays; with
; another `.msu`, or none, the bank. When it is on, the sound effects go up
; from the ROM: the `.msu`'s were made for an ARAM with no music in it.
.ifdef MSU_VERSIONS

; Per directory entry of the music, the version in ARAM: 0 the bank's, n
; `msv_first`'s row plus n - 1. In the gap of FAR_MUSIC, which nothing else
; uses —the same gap `MUS_MPY_B` came out of—: 180 bytes per entry of ABL's
; directory did not fit in the far RAM the linker has left.
FAR_VID = FAR_MUSIC + $100
.assert SE_FIRST <= $100, error, "FAR_VID has a byte per music entry, up to $100"
; The IRQ's scratch, and the main code's: `msv_pitch_l` runs inside
; `irq_music`, which lands anywhere, so the two never share bytes.
MSV_P = FAR_MUSIC + $92         ; word: the pitch, in and out
MSV_F = FAR_MUSIC + $94         ; word: the factor
MSV_S = FAR_MUSIC + $96         ; word
MSV_ON = FAR_MUSIC + $98        ; 0 not decided, 1 on, 2 off
MSV_E = FAR_MUSIC + $99         ; the entry being looked up
MSV_W = FAR_MUSIC + $9A         ; three bytes: where in the `.msu`
MSV_M = FAR_MUSIC + $9D         ; word: the main code's scratch
.assert MSV_M + 2 <= MUS_LOG_ON, error, "the versions' bytes run into MUS_LOG_ON"
; The PPU's product, all three bytes; registers.s names only the middle one.
MSV_MPYL = $2134
MSV_MPYH = $2136
; A gap in the `.msu` shorter than this is read through rather than sought
; over: on the FX Pak a seek with no track playing is some 48 ms, and the
; data port gives a byte every few CPU cycles. See
; tasks/every-audio-package-at-its-own-quality-in-the-msu.md.
MSV_SKIP_MAX = $2000

.segment "FAR2"

; Whether to take the versions, once: on if there is an MSU-1, the `.msu` is
; this cartridge's and track MSV_PROBE is not on the card. A track playing
; already says the tracks are there. Called at every package load, before
; `se_msu_prepare`.
.proc msv_prepare
.a8
.i16
    lda f:MSV_ON
    bne decided
    lda #2
    sta f:MSV_ON                ; off unless shown otherwise
    lda f:MSU_HAS
    beq decided
    lda f:MSU_PLAYING
    bne decided
    jsl f:msu_data_valid_l
    cmp #1
    bne decided
.if ::MSV_PROBE <> 0   ; `::`: inside a `.proc` ca65 cannot know yet it is not a local
    lda #<MSV_PROBE
    sta f:MSU_TRACK
    lda #>MSV_PROBE
    sta f:MSU_TRACK + 1
    ldx #0
opening:
    lda f:MSU_STATE
    and #$40                    ; still opening it
    beq opened
    inx
    cpx #MSU_WAIT
    bcc opening
    bra decided                 ; no answer: as if it were there
opened:
    lda f:MSU_STATE
    and #$08                    ; the track is missing
    beq decided
.endif
    lda #1
    sta f:MSV_ON
    lda #2
    sta f:MSU_SE                ; the sound effects, from the ROM
    lda #$FF                    ; and the port, nowhere: the first one seeks
    sta f:MSU_SE_NEXT
    sta f:MSU_SE_NEXT + 1
    sta f:MSU_SE_NEXT + 2
decided:
    rts
.endproc

; The version of music entry A in the package loaded last, PKG_LOADED, in A,
; and X at its row of `msv_list`; 0 if the package does not have it, or the
; versions are off. Eight-bit A, clobbers X.
.proc msv_vid
.a8
.i16
    sta f:MSV_E
    lda f:MSV_ON
    cmp #1
    bne none
    rep #$30
.a16
    lda f:PKG_LOADED
    asl a
    sta f:MSV_M
    asl a
    clc
    adc f:MSV_M                 ; six bytes a package
    tax
    lda f:msv_pkg, x
    tax
    sep #$20
.a8
other:
    lda f:msv_list, x
    cmp f:MSV_E
    beq found
    bcs none                    ; by entry, and $FF closes it
    inx
    inx
    inx
    inx
    inx
    bra other
found:
    lda f:msv_list + 1, x
    rts
none:
    lda #0
    rts
.endproc

; C at 1 if entry A, in ARAM and wanted, has another package's version: it
; has to go up again. The song playing's never: its samples do not move.
; Keeps X.
.proc msv_stale
.a8
.i16
    phx
    cmp #SE_FIRST
    bcs keep
    pha
    rep #$20
.a16
    and #$00FF
    tax
    sep #$20
.a8
    lda f:FAR_WANTS, x
    cmp #2
    beq keep_a
    pla
    jsr msv_vid
    pha
    lda f:MSV_E
    rep #$20
.a16
    and #$00FF
    tax
    sep #$20
.a8
    pla
    cmp f:FAR_VID, x
    beq keep
    plx
    sec
    rts
keep_a:
    pla
keep:
    plx
    clc
    rts
.endproc

; Entry PKG_S is about to be placed: it takes the package's version. Keeps
; A.
.proc msv_take
.a8
.i16
    pha
    lda f:PKG_S
    cmp #SE_FIRST
    bcs ready
    jsr msv_vid
    pha
    lda f:MSV_E
    rep #$20
.a16
    and #$00FF
    tax
    sep #$20
.a8
    pla
    sta f:FAR_VID, x
ready:
    pla
    rts
.endproc

; C at 1 if PKG_S is a music entry with a version from the `.msu`.
.proc msv_is
.a8
.i16
    lda f:PKG_S
    cmp #SE_FIRST
    bcs no
    rep #$20
.a16
    and #$00FF
    tax
    sep #$20
.a8
    lda f:FAR_VID, x
    beq no
    sec
    rts
no:
    clc
    rts
.endproc

; Uploads PKG_S's version, whole, from the `.msu` to PKG_A: PKG_X7 is
; already its row. Where it is comes from the package's list; if the port
; was left before it and not far, the bytes in between are read and thrown
; away instead of seeking. If the seek does not answer, nothing goes up and
; the entry plays what was there.
.proc msv_upload
.a8
.i16
    lda f:PKG_S
    jsr msv_vid                 ; X at its row in `msv_list`
    rep #$20
.a16
    lda f:msv_list + 2, x
    sta f:MSV_W
    sep #$20
.a8
    lda f:msv_list + 4, x
    sta f:MSV_W + 2
    rep #$30
.a16
    lda f:PKG_LOADED
    asl a
    sta f:MSV_M
    asl a
    clc
    adc f:MSV_M
    tax
    lda f:msv_pkg + 2, x        ; where the package's run starts
    clc
    adc f:MSV_W
    sta f:MSV_W
    sep #$20
.a8
    lda f:msv_pkg + 4, x
    adc f:MSV_W + 2
    sta f:MSV_W + 2
    rep #$30
.a16
    lda f:PKG_X7
    tax
    lda f:sample_table + 3, x
    sta f:PKG_LENGTH
    ; Ahead of where the port was left, and close: read through.
    sep #$20
.a8
    lda f:MSU_SE_NEXT + 2
    cmp f:MSV_W + 2
    bne seek
    rep #$20
.a16
    lda f:MSV_W
    sec
    sbc f:MSU_SE_NEXT
    bcc seek_a16                ; behind it
    cmp #MSV_SKIP_MAX
    bcs seek_a16
    tax
    beq in_place_a16
    sep #$20
.a8
skip:
    lda f:MSU_DATA
    dex
    bne skip
    bra in_place
.a16
seek_a16:
    sep #$20
.a8
seek:
    rep #$20
.a16
    lda f:MSV_W + 2
    and #$00FF
    tay
    lda f:MSV_W
    jsl f:msu_data_seek_l       ; returns with 8-bit A
.a8
    bcc in_place
    rts                         ; no answer: MSU_SE_NEXT is nowhere already
.a16
in_place_a16:
    sep #$20
.a8
in_place:
    rep #$20
.a16
    lda f:MSV_W
    clc
    adc f:PKG_LENGTH
    sta f:MSU_SE_NEXT           ; where it will be left
    sep #$20
.a8
    lda f:MSV_W + 2
    adc #0
    sta f:MSU_SE_NEXT + 2
    jsl f:msu_a_aram_l
    rts
.endproc

; `sample_block`'s: C at 1 if PKG_S is a version, which went up whole. Its
; directory entry is the caller's, as with the ROM's.
.proc msv_block
.a8
.i16
    jsr msv_is
    bcc no
    jsr msv_upload
    sec
no:
    rts
.endproc

; `se_msu_upload`'s, from bank 1: C at 1 if PKG_S is a version, which went
; up whole with its directory entry.
.proc msv_whole_l
.a8
.i16
    jsr msv_is
    bcc no
    jsr msv_upload
    jsr write_directory
    sec
no:
    rtl
.endproc

; The pitch in MSV_P, written by the stream for the bank's version of entry
; A, for the version in ARAM: times its factor, rounded, and an octave down
; while it goes past $3FFF, as `pitch_for` in rm2k-snes-audio does. Inside
; `irq_music`: it touches only its own scratch, and keeps X and Y.
;
; P × F over 4096, with F up to $7FFF and P up to $3FFF. The PPU multiplies
; sixteen bits by eight, both signed, so F goes in two bytes: H = P × F's
; high byte, which is positive; L = P × its low byte taken as signed, plus
; P × 256 when that byte was negative. P × F = 256 × H + L, and adding 2048
; and dropping twelve bits is adding L + 2048 over 256 to H and dropping
; four. While a big picture zooms the multiplier is the screen's matrix
; —see `mpym`—, and it multiplies by shifts.
.proc msv_pitch_l
.a8
.i16
    phx
    phy
    rep #$30
.a16
    and #$00FF
    tax
    lda f:FAR_VID, x
    and #$00FF
    bne scaled
    jmp ready
scaled:
    dec a
    sta f:MSV_S
    txa
    asl a
    tax
    lda f:msv_first, x
    clc
    adc f:MSV_S
    sec
    sbc #MSV_ROW0
    asl a
    tax
    lda f:msv_factor, x
    sta f:MSV_F
    sep #$20
.a8
    lda f:BIG_FLAGS
    and #BIG_M7
    beq by_ppu
    jmp by_hand
by_ppu:
    lda f:MSV_P
    sta f:M7A
    lda f:MSV_P + 1
    sta f:M7A
    lda f:MSV_F                 ; the low byte, signed
    sta f:M7B
    rep #$20
.a16
    lda f:MSV_MPYL
    clc
    adc #$0800                  ; the rounding
    sta f:MSV_S
    sep #$20
.a8
    lda f:MSV_MPYH
    adc #0
    xba
    lda f:MSV_S + 1
    rep #$20
.a16
    sta f:MSV_S                 ; (L + 2048) / 256, signed
    sep #$20
.a8
    lda f:MSV_F + 1             ; the high byte, at most $7F
    sta f:M7B
    rep #$20
.a16
    lda f:MSV_MPYL
    tay                         ; H, low word
    sep #$20
.a8
    lda f:MSV_MPYH
    rep #$20
.a16
    and #$00FF
    tax                         ; and high
    lda f:MSV_F
    and #$0080
    beq added_p
    tya
    clc
    adc f:MSV_P                 ; P × 256, over 256
    tay
    txa
    adc #0
    tax
added_p:
    lda f:MSV_S
    bpl positive
    dex                         ; its sign, into the high word
positive:
    tya
    clc
    adc f:MSV_S
    tay
    txa
    adc #0
    tax
    lda #4                      ; X:Y is P × F + 2048 over 256
    bra shift
by_hand:
.a8
    rep #$30
.a16
    ldx #0
    ldy #0
    lda f:MSV_F
    asl a                       ; its bit 15 is zero
    sta f:MSV_F
    lda #15
one_bit:
    pha
    tya
    asl a
    tay
    txa
    rol a
    tax
    lda f:MSV_F
    asl a
    sta f:MSV_F
    bcc no_add
    tya
    clc
    adc f:MSV_P
    tay
    txa
    adc #0
    tax
no_add:
    pla
    dec a
    bne one_bit
    tya
    clc
    adc #$0800
    tay
    txa
    adc #0
    tax
    lda #12
shift:
    pha
    txa
    lsr a
    tax
    tya
    ror a
    tay
    pla
    dec a
    bne shift
octave:
    cpx #0
    bne down
    cpy #$4000
    bcc result
down:
    txa
    lsr a
    tax
    tya
    ror a
    tay
    bra octave
result:
    tya
    sta f:MSV_P
ready:
    sep #$20
.a8
    ply
    plx
    rtl
.endproc

.endif
