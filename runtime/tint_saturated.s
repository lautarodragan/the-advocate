; --- the screen tint's saturation, a palette at a time -------------------------
;
; `saturate_color` —tint.s— works out one colour with the console's
; multiplier and divider, some five lines of the screen each: with a tint
; that saturates, a map's hundred and sixty colours took four frames, and
; LISA: The First's fade into its map 3 ran at 39 frames a second
; (tasks/lisa-the-first-the-fade-into-map-3-runs-at-two-thirds-of-the-speed.md).
; Here the same arithmetic goes in tables, and gives the same colours to the
; bit, in about a line each:
;
; * **The gray**, from two tables in the cartridge indexed by the colour's
;   two bytes: the high byte of their sum is `31 - gray`, exactly. Where they
;   come from is light.rs, in rm2k-snes-mapdata.
; * **What a channel becomes** depends only on its distance to the gray, `d`:
;   `channel' = gray + near(d)`. So there is one table of 63 entries for the
;   three channels of every colour, `SAT_NEAR`, and it changes only with
;   the saturation: `sat_tables` builds it.
;
; A colour like the one before —the blacks at the end of a palette— takes
; the result already there.
;
; `saturate_color` stays for who saturates a few colours once: a character's
; flash and the battle's scene.

.pushseg
.segment "LOOSE_tint_saturated"

; `gray + near(d)` for `d` from -31 to 31, as bytes, with `SAT_BIAS` added
; so that none is negative: past 100 a channel goes from -31 to 62 before it
; is capped, which is the loop's to do. At the end of `pal_buf`, which is
; free while a palette is tinted: who builds one there —`build_palette`, for
; a picture— goes up to 224, and `flash_range`, which does reach it, builds
; its own after the tint. It does not last from one half of a fade's step to
; the other, for that reason: each one builds it.
SAT_NEAR = pal_buf + 448
SAT_BIAS = 32                   ; up to 100
SAT_BIAS_OVER = 96              ; past it

LIGHT_TABLES

; `SAT_NEAR` for the tint's saturation, or nothing if it is neutral. Walked
; from entry to entry, as `channel_table` does its own: the remainder takes
; the saturation each step. Clobbers A, X and Y, and `temp`.
.proc sat_tables
.a8
.i16
    lda tint_s
    cmp #TINT_NEUTRAL
    bne needed
    rtl
needed:
    bcs over

    ; Up to 100, the interpolation `(gray * (100 - s) + channel * s) / 100`
    ; is `gray + floor(d * s / 100)`. Down from `d = 31`, so that the floor
    ; is the same walk at both sides of zero.
    sta WRMPYA
    lda #31
    sta WRMPYB                  ; starts: the product takes eight cycles
    nop
    nop
    nop
    nop
    ldx RDMPYL
    stx WRDIVL
    lda #TINT_NEUTRAL
    sta WRDIVB                  ; starts: the quotient takes sixteen cycles
    nop
    nop
    nop
    nop
    nop
    nop
    nop
    nop
    lda RDDIVL
    clc
    adc #SAT_BIAS
    xba                         ; the entry, in A's high byte
    lda RDMPYL                  ; the remainder, in the low one
    ldx #62
below:
    xba
    sta SAT_NEAR, x
    xba
    sec
    sbc tint_s
    bcs same
    adc #TINT_NEUTRAL           ; the carry is clear: `bcs` did not branch
    xba
    dec a
    xba
same:
    dex
    bpl below
    rtl

    ; Past 100 the channel goes away from the gray by `|d| * (s - 100) /
    ; 100`, truncated, at both sides: one half and its mirror.
over:
    sbc #TINT_NEUTRAL           ; the carry is set: `bcs` branched
    sta temp
    lda #SAT_BIAS_OVER
    sta temp + 1                ; the entry above the gray
    sta temp + 2                ; and the one below
    ldx #0
    ldy #31
    lda #0                      ; the remainder
away:
    xba
    lda temp + 1
    sta SAT_NEAR + 31, x
    lda temp + 2
    sta SAT_NEAR, y
    inc temp + 1
    dec temp + 2
    xba
    clc
    adc temp                    ; under 200
    cmp #TINT_NEUTRAL
    bcc fits
    sbc #TINT_NEUTRAL           ; the carry is set
    inc temp + 1
    dec temp + 2
fits:
    inx
    dey
    bpl away
    rtl
.endproc

; A channel already at five bits in A, through `SAT_NEAR`: A sixteen bits,
; `tint_count` with `31 - gray`. The index is `d + 31`, and what comes out of
; the table minus `31 - gray` and minus the bias is the channel saturated:
; the `sbc` takes one more than it says because the carry is clear, and the
; bias is 32 and not 31 for that. Leaves it in X.
.macro SATURATE over
.local positive, fits
    clc
    adc tint_count
    tax
    lda SAT_NEAR, x
    and #$00FF
.if over
    sbc sat_acc                 ; the same, plus what `SAT_BIAS_OVER` adds
    bpl positive
    lda #0
positive:
    cmp #32
    bcc fits
    lda #31
fits:
.else
    sbc tint_count
.endif
    tax
.endmacro

; The loop, once per side of 100: the cap past it costs some thirty cycles a
; colour. As in `neutral_colors`, the green and the blue are read one byte
; early.
.macro SATURATED_LOOP over
.local each, first, done
    lda [tint_ptr], y
    bra first
each:
    lda [tint_ptr], y
    cmp temp
    bne first
    lda cgram_shadow - 2, y     ; the same as the one before
    sta cgram_shadow, y
    iny
    iny
    cpy tint_end
    bne each
    jmp done
first:
    sta temp
    and #$00FF                  ; the gray, from the two bytes
    asl a
    tax
    lda f:light_low, x
    sta tint_count
    lda temp + 1
    and #$007F                  ; with no bit 15, and without `temp + 2`
    asl a
    tax
    lda f:light_high, x
    adc tint_count              ; the `asl` left the carry clear
    xba
    and #$00FF
    sta tint_count              ; 31 - gray
.if over
    adc #SAT_BIAS_OVER - SAT_BIAS       ; clear too: the sum is under 8192
    sta sat_acc
.endif

    lda temp                    ; the red
    and #$001F
    SATURATE over
    lda table_r, x
    and #$001F
    sta temp + 2

    lda temp                    ; the green
    lsr a
    lsr a
    lsr a
    lsr a
    lsr a
    and #$001F
    SATURATE over
    lda table_g - 1, x
    and #$1F00                  ; times 256
    lsr a
    lsr a
    lsr a                       ; to bits 5 to 9
    ora temp + 2
    sta temp + 2

    lda temp + 1                ; the blue, at bits 2 to 6 of the high byte
    lsr a
    lsr a
    and #$001F
    SATURATE over
    lda table_b - 1, x
    and #$1F00                  ; times 256
    asl a
    asl a                       ; to bits 10 to 14
    ora temp + 2
    sta cgram_shadow, y
    iny
    iny
    cpy tint_end
    beq done
    jmp each
done:
.endmacro

; `neutral_colors` —tint.s—, for a saturation that is not: the saturation
; first and then the tables, which is `ToneBlit`'s order. The other way round
; the gray would be the tinted colour's. `SAT_NEAR` is `sat_tables`' by now.
; Clobbers `tint_count` too.
.proc tint_colors_saturated
.a16
.i16
    lda tint_s
    and #$00FF
    cmp #TINT_NEUTRAL
    bcc under
    jmp over
under:
    SATURATED_LOOP 0
    rtl
over:
    SATURATED_LOOP 1
    rtl
.endproc
.a8                             ; as the next file expects it
.assert pal_buf + 512 >= SAT_NEAR + 63, error, "SAT_NEAR does not fit in pal_buf"

.popseg
