; --- RM2k's clear colour, out of the tint ---------------------------------------
;
; Where a map draws nothing RM2k shows the screen it draws on, black, and no
; tint reaches it: the tone goes over the tiles, the panorama and the
; characters. Here that black is an entry of the background's like any other,
; because what blends with the map needs it opaque, and because a screen
; flash, which RM2k lays over the finished screen, does reach it. So the
; converter gives it an entry apart from a drawn black's, the first of the
; background's, and marks its word with bit 15, which colour memory has no
; use for: `NOTHING_MARK` in Wally. A tint that darkens leaves it black
; anyway; one that brightens would lift it, and LISA: The First's first room
; sat in navy
; (tasks/a-brightening-tint-lifts-the-black-where-the-map-draws-nothing.md).
;
; A map with no entry left for it shares the drawn black's, unmarked, and
; there the tint reaches it.

.pushseg
.segment "FAR4"

; From `apply_tint_a`, right after `tint_palette`: if the palette it tinted
; starts with the clear colour, that entry of the shadow goes back to what
; RM2k shows there. `tint_cgadd` and `tint_ptr` are as `tint_palette` leaves
; them: the pointer goes with the shadow's index, see `palette_at`. With a
; palette of no colours it reads what is not a colour, and at worst writes an
; entry nobody draws with. Clobbers A and Y.
.proc nothing_untinted
.a8
.i16
    rep #$20
.a16
    lda tint_cgadd
    and #$00FF
    asl a                       ; two bytes per colour
    tay
    lda [tint_ptr], y
    bpl drawn
    lda #0
.ifdef sand_table
    ; But the sandstorm's overlay is over the whole screen: what it adds,
    ; which is what `sand_tint` just left in these three, as a channel in the
    ; high byte of each.
    lda f:WEATHER_L
    and #$00FF
    eor #WEATHER_SAND
    beq storm
    lda #0
    bra black
storm:
    lda comp_or23 + 1           ; the blue
    and #$001F
    xba
    lsr a
    lsr a
    lsr a                       ; to bits 5 to 9
    sta temp
    lda comp_or01 + 3           ; the green
    and #$001F
    ora temp
    asl a
    asl a
    asl a
    asl a
    asl a
    sta temp
    lda comp_or01 + 1           ; the red
    and #$001F
    ora temp
black:
.endif
    sta cgram_shadow, y
drawn:
    sep #$20
.a8
    rtl
.endproc

.popseg
