.segment "CODE"

; --- the flashes ------------------------------------------------------------
;
; RM2k flashes a character by blending its drawing toward a color for a few
; frames. Here the drawing is a CGRAM palette, so flashing is uploading that
; palette blended, and turning it off is uploading it again as it was.
;
; The blend is done **before** the color reaches CGRAM, and the blended
; channel is looked up in `pure`, the screen tint's own tables: that way the
; tint of a flashing character is the same computation as everyone else's
; and there are no two places that can differ. See `flash_direct`.

; The flash palettes, in far RAM: one per flash slot, thirty-two bytes each,
; and the vblank uploads all the ones left pending. It has to be one per
; slot: with a single one, two live flashes in the same frame overwrote each
; other, the last one's was uploaded, and the frame that turns off the first
; never reached CGRAM. They do not fit in the BSS. **They do not travel in
; the save**: they last one frame.
.pushseg
.segment "FARBSS"
FAR_FLASH_PAL: .res FLASH_MAX * 32
.popseg

; Stores the flash carried by the six operands that follow Y.
.proc flash_start
.a8
.i16
    ldx #$0000
seek:
    lda flash_ev, x
    cmp #FLASH_FREE
    beq set2
    rep #$20
.a16
    txa
    clc
    adc #FLASH_STRIDE
    tax
    cmp #FLASH_MAX * FLASH_STRIDE
    sep #$20
.a8
    bcc seek
    rts                         ; no slot: this flash is lost

set2:
    lda [code_ptr], y           ; the target
    sta flash_ev + 0, x
    iny
    lda [code_ptr], y
    sta flash_ev + 1, x         ; r
    iny
    lda [code_ptr], y
    sta flash_ev + 2, x         ; g
    iny
    lda [code_ptr], y
    sta flash_ev + 3, x         ; b
    iny
    lda [code_ptr], y
    sta flash_ev + 4, x         ; strength
    iny
    lda [code_ptr], y
    sta flash_ev + 5, x         ; how many frames
    stz flash_ev + 6, x         ; just starting
    rts
.endproc

; Which sprite palette the target in A is drawn with, or $FF if it is not
; drawn. The hero carries it in `hero_pal`, already shifted; an event, in the
; attribute byte of its row.
.proc target_palette
.a8
.i16
    cmp #$00
    bne from_event
    lda hero_pal
    lsr a                       ; hero_pal comes shifted one place
    and #$07
    rts
from_event:
    dec a
    jsr event_npc
    cpy #$FFFF
    bne has
    lda #$FF
    rts
has:
    lda npc_buf + 7, y
    lsr a
    and #$07
    rts
.endproc

; One frame of all the flashes.
.proc flashes_tick
.a8
.i16
    ldx #$0000
other:
    lda flash_ev, x
    cmp #FLASH_FREE
    beq next
    phx
    jsr one_flash
    plx
next:
    rep #$20
.a16
    txa
    clc
    adc #FLASH_STRIDE
    tax
    cmp #FLASH_MAX * FLASH_STRIDE
    sep #$20
.a8
    bcc other
    rts
.endproc

; One frame of the flash in slot X: advances, computes how strong it should be
; and uploads the palette. When it goes past the frames it lasts, the slot is
; freed: the previous frame already uploaded it with zero strength, that is,
; as it was.
.proc one_flash
.a8
.i16
    lda flash_ev + 6, x
    inc a
    sta flash_ev + 6, x
    cmp flash_ev + 5, x
    bcc still
    beq still                   ; the last frame goes with zero strength
    lda #FLASH_FREE
    sta flash_ev + 0, x
    rts

still:
    ; The strength: power * (frames - k) / frames, which is the closed form of
    ; the computation easyrpg does frame by frame.
    lda flash_ev + 5, x
    sec
    sbc flash_ev + 6, x
    sta WRMPYA
    lda flash_ev + 4, x
    sta WRMPYB                  ; the product takes eight cycles
    nop
    nop
    nop
    nop
    rep #$20
.a16
    lda RDMPYL
    sta WRDIVL
    sep #$20
.a8
    lda flash_ev + 5, x
    sta WRDIVB                  ; the quotient takes sixteen
    nop
    nop
    nop
    nop
    nop
    nop
    nop
    nop
    lda RDDIVL
    asl a
    asl a
    asl a                       ; easyrpg's alpha is the strength times eight
    sta flash_alpha
    jmp paint_flash
.endproc

; Uploads the palette of the target of slot X with the strength already in
; `flash_alpha`.
.proc paint_flash
.a8
.i16
    lda flash_ev + 0, x
    jsr target_palette
    cmp #$FF
    beq ready                   ; not drawn: no palette to touch
    rep #$20
.a16
    and #$00FF
    sta flash_slot
    sep #$20
.a8
    ; In `FAR3` and without the tables: see `flash_direct`.
    jsl f:flash_direct
ready:
    rts
.endproc

; The tint's three channel tables, without flash, and their copy in `pure`.
;
; The copy exists because of the frame budget: what blends on top of the
; working tables —the pictures, the battle's tone— puts the tint-only ones
; back by copying ninety-six bytes and not rebuilding them, ninety-six
; products and ninety-six divisions. And a character's flash looks the tint
; up here, in `flash_direct`.
.proc tint_tables
.a8
.i16
    lda tint_r
    ldx #.loword(pure)
    jsr channel_table
    lda tint_g
    ldx #.loword(pure) + 32
    jsr channel_table
    lda tint_b
    ldx #.loword(pure) + 64
    jsr channel_table
    ; fallthrough
.endproc

; The working tables, exactly as the tint-only ones were left.
.proc restore_tables
.a8
.i16
    ldx #$0000
    rep #$20                    ; two entries at a time: a fade does this on
.a16                            ; every step
copy:
    lda pure + 0, x
    sta table_r, x
    lda pure + 32, x
    sta table_g, x
    lda pure + 64, x
    sta table_b, x
    inx
    inx
    cpx #32
    bne copy
    sep #$20
.a8
    rts
.endproc

; --- a character's flash, in FAR3 --------------------------------------------
;
; Each channel of the character's sixteen colors is blended toward the
; flash and looked up in the tint: `pure[(dest * a + c * (255 - a)) / 255]`,
; the quotient floored, with the console's multiplier and divider. Until
; 2026-11-17 this was done with tables —`palette_with_flash` built the 96
; entries of the three channels blended, ran the palette through them as
; `build_palette` and put the tint-only ones back—, and this path gave the
; same thing only for the 48 channels it needs: ~32 of the frame's 262 lines
; per flash and per frame against ~40, and a battle animation on an event
; flashes it ten frames, three times —"Hit A", on the lamps of map 11—. See
; tasks/abl-lazer-teeth-s-rock-lags.md.
;
; The blend is easyrpg's put into five bits: `dest * a + channel * (255 -
; a)` over 255, with `a` the level times eight —`Flash::MakeColor` and the
; `PIXMAN_OP_OVER` of `BlendBlit`—. That the space is five bits and not
; eight is what makes the result not RM2k's but the one the same
; computation gives with five bits. It is a declared debt, and one of those
; that cannot be measured with a comparison: it needs an EasyRPG capture
; taken during a flash. The destination and the channel are five bits —the
; converter lets nothing else through, neither in the events nor in the
; battle animations—, so the blend does not overflow.
;
; **And it goes before the tint, not after.** easyrpg does it the other way
; round —`ToneBlit` and then `BlendBlit`— but there the tone belongs to the
; sprite and here the tint belongs to the whole screen. With a neutral tint
; it makes no difference; with a tint, the ROM does `tint(flash(c))` and
; RM2k `flash(tone(c))`. Another declared debt of the same kind, and the
; only place it shows is in a page that tints and flashes at the same time.
;
; **Saturation goes before the blend**, as in `build_palette`, because it
; needs the three channels together: c is the saturated channel. Saturating
; is the expensive part —three products and a division per channel, ~125
; lines for a palette—, so the sixteen colors are saturated once and kept
; in `FAR_FLASH_SAT`. With the tables it ran on every frame of the flash:
; 124 lines, and the tick overran the frame for the whole of "Hit A". It is
; not rare: the opening leaves the screen at saturation 40 (maps 4 and 7,
; `TintScreen` 100, 100, 100, 40) and the tint survives the doors, so
; taro's game reached map 11 like that and lost ~33 frames per stone where
; the harness, with a neutral tint, lost 2-7.
;
; In `FAR3` because bank 0 has no room and bank 1 had too little in ABL's
; MSU test cartridge; the low RAM and the registers with absolute
; addressing, as `sand_flash` does, because the data bank is the main
; loop's. Enters from `paint_flash` with X on the flash slot and
; `flash_slot`, `flash_alpha` set; points the palette and builds it in its
; slot's place of `FAR_FLASH_PAL`, waiting for the vblank.
;
; **Not in `pal_buf`**, whose first sixteen entries it used until 2026-12-25:
; the screen's flash keeps the map's colours there from its odd frame to its
; even one, and this runs in between. The background starts at `CGRAM_BASE`,
; which is under 16 in a game whose System leaves entries free, and what was
; there went up as this character's colours: A Blurred Line's map 311, black
; around the room under an orange screen.
.pushseg
.segment "FARBSS"
; The saturated colors of each slot's palette, and what they were saturated
; from: `tint_s` and the palette's three-byte address, which is ROM. Equal
; key, same colors: a tint that changes the saturation mid-flash is seen.
FAR_FLASH_SAT: .res FLASH_MAX * 32
FAR_FLASH_SAT_KEY: .res FLASH_MAX * 4
.popseg
.pushseg
.segment "FAR3"

; One channel of the color in `temp`, already shifted down and masked in A
; (sixteen bits): blended toward the flash, looked up in `pure` at `table`,
; and put into `temp + 2` shifted left by `up`.
.macro FLASH_CHANNEL dest_times_a, table, up
    sep #$20
.a8
    sta WRMPYB                  ; c * (255 - a): eight cycles
    rep #$20
.a16
    lda dest_times_a
    clc
    adc RDMPYL
    sta WRDIVL
    sep #$20
.a8
    lda #255
    sta WRDIVB                  ; over 255: sixteen cycles
    rep #$20
.a16
    nop
    nop
    nop
    nop
    nop
    nop
    nop
    lda RDDIVL                  ; at most 31: the high byte is zero
    tax
    lda pure + table, x
    and #$001F
.if up = 5
    xba
    lsr a
    lsr a
    lsr a
.elseif up = 10
    xba
    asl a
    asl a
.endif
    ora temp + 2
    sta temp + 2
.endmacro

.proc flash_direct
.a8
.i16
    stx flash_slot_ofs
    ; The character's palette, in the map's sprite palettes: sixteen
    ; colors, and in CGRAM the upper half starts at color 128.
    rep #$20
.a16
    lda flash_slot
    asl a
    asl a
    asl a
    asl a
    asl a                       ; thirty-two bytes per palette
    sta temp
    ldx map_ofs
    lda f:map_table + M_PTR_SPRITE_CGRAM, x
    clc
    adc temp
    sta tint_ptr
    sep #$20
.a8
    lda f:map_table + M_PTR_SPRITE_CGRAM + 2, x
    sta tint_ptr + 2
    ; The leaders' palette holds the colours of the leader the converter put
    ; first, and the one leading uploads its own over them —`apply_tint`,
    ; from `hero_cgram`—: those are the ones flashed, or the flash's last
    ; frame gives the hero another actor's colours until the next tint. Two
    ; bytes back, so that its fifteen land from entry 1: entry 0 is never
    ; drawn. Zounds' cave, map 114, until 2026-11-29: see
    ; `test_flash_leader.py` in the test game.
    lda hero_cgram + 2
    beq not_the_leaders
    lda hero_pal
    lsr a
    cmp flash_slot
    bne not_the_leaders
    rep #$20
.a16
    lda hero_cgram
    sec
    sbc #2
    sta tint_ptr
    sep #$20
.a8
    lda hero_cgram + 2
    sbc #0
    sta tint_ptr + 2
not_the_leaders:
    rep #$20
.a16
    lda flash_slot_ofs
    asl a
    asl a                       ; from eight bytes per slot to thirty-two
    sta flash_pal_at
    lda flash_slot
    asl a
    asl a
    asl a
    asl a                       ; sixteen colors per palette
    clc
    adc #128
    sep #$20
.a8
    sta tint_cgadd
    lda tint_s
    cmp #TINT_NEUTRAL
    beq unsaturated
    jsr saturated_colors        ; `tint_ptr` to them
unsaturated:
    ; dest * a for each channel, once: `sat_r`, `sat_g` and `sat_b` are
    ; `build_palette`'s, which does not run on this path.
    ldx flash_slot_ofs
    lda flash_ev + 1, x
    sta WRMPYA
    lda flash_alpha
    sta WRMPYB
    nop
    nop
    nop
    nop
    rep #$20
.a16
    lda RDMPYL
    sta sat_r
    sep #$20
.a8
    lda flash_ev + 2, x
    sta WRMPYA
    lda flash_alpha
    sta WRMPYB
    nop
    nop
    nop
    nop
    rep #$20
.a16
    lda RDMPYL
    sta sat_g
    sep #$20
.a8
    lda flash_ev + 3, x
    sta WRMPYA
    lda flash_alpha
    sta WRMPYB
    nop
    nop
    nop
    nop
    rep #$20
.a16
    lda RDMPYL
    sta sat_b
    sep #$20
.a8
    ; And 255 - a, which stays in the multiplier for the 48 channels: the
    ; divider does not touch it.
    lda #255
    sec
    sbc flash_alpha
    sta WRMPYA
    rep #$20
.a16
    ldy #$0000
each:
    lda [tint_ptr], y
    sta temp                    ; the original color
    stz temp + 2
    and #$001F
    FLASH_CHANNEL sat_r, 0, 0
    lda temp
    lsr a
    lsr a
    lsr a
    lsr a
    lsr a
    and #$001F
    FLASH_CHANNEL sat_g, 32, 5
    lda temp
    xba
    lsr a
    lsr a
    and #$001F
    FLASH_CHANNEL sat_b, 64, 10
    tya
    clc
    adc flash_pal_at
    tax
    lda temp + 2
    sta f:FAR_FLASH_PAL, x
    iny
    iny
    cpy #32
    beq built
    jmp each
built:
    sep #$20
.a8
.ifdef sand_table
    jsl f:sand_flash            ; the sandstorm's grains do not flash
.endif
    ldx flash_slot_ofs
    lda tint_cgadd
    sta flash_ev + 7, x         ; and it is left waiting for the vblank
    sec
    rtl
.endproc

; The sixteen colors at `tint_ptr` saturated as `build_palette` does it,
; and `tint_ptr` pointed at them: from any slot's cache that holds them, and
; if none does, saturated into this slot's. Any slot's and not only its own
; because a "Hit A" flashes the same palette three times and each flash may
; take another slot: with only its own, each one saturated again, ~125 lines.
.proc saturated_colors
.a8
.i16
    ldx #(FLASH_MAX - 1) * 4
look:
    lda tint_s
    cmp f:FAR_FLASH_SAT_KEY, x
    bne other
    lda tint_ptr
    cmp f:FAR_FLASH_SAT_KEY + 1, x
    bne other
    lda tint_ptr + 1
    cmp f:FAR_FLASH_SAT_KEY + 2, x
    bne other
    lda tint_ptr + 2
    cmp f:FAR_FLASH_SAT_KEY + 3, x
    bne other
    jmp found
other:
    dex
    dex
    dex
    dex
    bpl look
    rep #$20
.a16
    lda flash_slot_ofs
    lsr a                       ; from eight bytes per slot to four
    tax
    sep #$20
.a8
    lda tint_s
    sta f:FAR_FLASH_SAT_KEY, x
    lda tint_ptr
    sta f:FAR_FLASH_SAT_KEY + 1, x
    lda tint_ptr + 1
    sta f:FAR_FLASH_SAT_KEY + 2, x
    lda tint_ptr + 2
    sta f:FAR_FLASH_SAT_KEY + 3, x
    rep #$20
.a16
    lda flash_slot_ofs
    asl a
    asl a                       ; from eight bytes per slot to thirty-two
    tax
    ldy #$0000
each:
    ; The channels as `build_palette` leaves them for `saturate_color`.
    lda [tint_ptr], y
    sta temp
    and #$001F
    sta sat_r
    lda temp
    lsr a
    lsr a
    lsr a
    lsr a
    lsr a
    and #$001F
    sta sat_g
    lda temp
    xba
    lsr a
    lsr a
    and #$001F
    sta sat_b
    sep #$20
.a8
    phx
    phy
    CALL0 saturate_color        ; at most 31 each, the high bytes at zero
    ply
    plx
    rep #$20
.a16
    lda sat_g
    asl a
    asl a
    asl a
    asl a
    asl a
    ora sat_r
    sta temp
    lda sat_b
    xba
    asl a
    asl a                       ; to bits 10 to 14
    ora temp
    sta f:FAR_FLASH_SAT, x
    inx
    inx
    iny
    iny
    cpy #32
    bne each
    sep #$20
.a8
    rep #$20
.a16
    lda flash_slot_ofs
    lsr a                       ; back to the key's offset
    tax
    sep #$20
.a8
found:
    rep #$20
.a16
    txa
    asl a
    asl a
    asl a                       ; from four bytes per key to thirty-two
    clc
    adc #.loword(FAR_FLASH_SAT)
    sta tint_ptr
    sep #$20
.a8
    lda #^FAR_FLASH_SAT
    sta tint_ptr + 2
    rts
.endproc
.popseg
