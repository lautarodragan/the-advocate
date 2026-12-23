.segment "CODE"

; --- the rain -------------------------------------------------------------------
;
; `Game_Screen::UpdateRain` and `Weather::DrawRain`, with RM2k's rule applied
; to the 256x224 screen: each drop lives twelve frames —`RAIN_LIFE`—, goes
; down four pixels and one to the left a frame, and an off one is born with a
; ten percent chance at a random place. **The drops are scaled to the
; surface**: RM2k has 20, 60 and 100 at 320x240, and here they are 15, 45 and
; 75, the same density —`RAIN_DROPS` in rm2k-snes-mapdata's `engine.rs`—.
; The ten percent is `RAIN_BORN` in 256, 10.2%: with `% 100` the divider was
; paid on every off drop of every frame. RM2k's randomness cannot be
; reproduced, so the rain has its own.
;
; Each drop is a 4x16 streak with the slope of RM2k's 6x24, two 8x8 objects
; —see `rain_oam`—, and not translucent: three opaque greys by the life it
; has left, which is where RM2k fades it, `RAIN_COLORS` in wally's
; `sprites/extras.rs`. **The rain is stuck to the map**, as in RM2k, where
; the drops' surface is the screen's size, wraps at the edges and is pasted
; shifted by the pan; until 2026-09-11 it was stuck to the screen, and taro
; saw it while walking. Of the 256 lines of the surface 224 are seen, so the
; density on screen is the same and some drops are born where nobody sees
; them.
;
; The state lives in far RAM: the weather's type and strength, how many drops
; there are and the rain's randomness —its own xorshift, seeded every time
; the weather changes— in `FAR_WEATHER`, and three bytes per drop —x, y and its
; life— in `FAR_RAIN`. The x and the y are on the 256x256 surface stuck to
; the map, so one byte is enough and each frame's step wraps around by
; itself; on screen it is that minus the scroll. The type and the strength
; travel in the save, `WEATHER_SAVED` bytes, as RM2k's do, and the drops do
; not: `load_game` starts them again.
;
; `rain_tick` and `rain_oam` run on every frame it rains and read with
; long addressing, which is one instruction per byte: with the WMADD window
; every drop paid for pointing at it.
.pushseg
.segment "FARBSS"
far_weather: .res 5
.popseg
FAR_WEATHER = .loword(far_weather)
WEATHER_SAVED = 2               ; of it, what `save_table` copies
.pushseg
.segment "FARBSS"
far_rain: .res 3 * RAIN_DROPS_MAX
.popseg
FAR_RAIN = .loword(far_rain)
WEATHER_L  = $7E0000 + FAR_WEATHER
RAIN_L     = $7E0000 + FAR_RAIN

; The weather at zero: no rain. On reset.
.proc weather_clear
.a8
.i16
    rep #$20
.a16
    lda #FAR_WEATHER
    sta WMADDL
    sep #$20
.a8
    stz WMADDH
    ldx #5
other:
    stz WMDATA
    dex
    bne other
    rts
.endproc

; `SetWeatherEffect`: `temp` the type, `temp + 1` the strength. If nothing
; changes it touches nothing; if it changes, the drops start off and the
; randomness goes back to its seed. It is called from the interpreter, with
; the data bank wherever the bytecode is: it only touches registers and low
; RAM.
.proc weather_set
.a8
.i16
    rep #$20
.a16
    lda #FAR_WEATHER
    sta WMADDL
    sep #$20
.a8
    stz WMADDH
    lda WMDATA
    cmp temp
    bne changes
    lda WMDATA
    cmp temp + 1
    bne changes
    rts
changes:
    rep #$20
.a16
    lda #FAR_WEATHER
    sta WMADDL
    sep #$20
.a8
    lda temp
    sta WMDATA
    lda temp + 1
    sta WMDATA
    lda temp
    cmp #WEATHER_RAIN
    bne none
    lda temp + 1
    beq weak
    cmp #1
    beq half
    lda #RAIN_DROPS_2
    bra how_many
half:
    lda #RAIN_DROPS_1
    bra how_many
weak:
    lda #RAIN_DROPS_0
    bra how_many
none:
    lda #0
how_many:
    sta WMDATA
    lda #<RAIN_SEED
    sta WMDATA
    lda #>RAIN_SEED
    sta WMDATA
    ; All off.
    rep #$20
.a16
    lda #FAR_RAIN
    sta WMADDL
    sep #$20
.a8
    ldx #(RAIN_DROPS_MAX * 3)
off:
    stz WMDATA
    dex
    bne off
.ifdef sand_table
    jsl f:sand_set              ; and the sandstorm's: see sandstorm.s
.endif
    rts
.endproc

; The rain's randomness, in `comp_mask`: the same xorshift as
; `events.next_random`. Returns with the new number in A, sixteen bits.
.proc rain_random
.a8
.i16
    rep #$20
.a16
    lda comp_mask
    asl a
    asl a
    asl a
    asl a
    asl a
    asl a
    asl a
    eor comp_mask
    sta comp_mask
    lsr a
    lsr a
    lsr a
    lsr a
    lsr a
    lsr a
    lsr a
    lsr a
    lsr a
    eor comp_mask
    sta comp_mask
    xba
    and #$FF00
    eor comp_mask
    sta comp_mask
    rts
.endproc

; One frame of rain —`Game_Screen::UpdateRain`—: a live drop falls and
; drifts, and one that ran out of life is born again wherever the randomness
; says. `comp_col` counts the drops and `comp_mask` carries the randomness;
; they belong to the message composer, which recomputes them on every
; character. X is the drop, three bytes at a time.
.proc rain_tick
.a8
.i16
    lda f:WEATHER_L + 2
    bne has
    rts
has:
    sta comp_col                ; how many
    rep #$20
.a16
    lda f:WEATHER_L + 3
    sta comp_mask
    sep #$20
.a8
    ldx #0
drop:
    lda f:RAIN_L + 2, x         ; its life
    beq off
    ; Alive: down four, one to the left, and one less life left.
    dec a
    sta f:RAIN_L + 2, x
    lda f:RAIN_L, x
    dec a
    sta f:RAIN_L, x
    lda f:RAIN_L + 1, x
    clc
    adc #4
    sta f:RAIN_L + 1, x
    bra next
off:
    ; It is born with a RAIN_BORN in 256 chance, at a random place.
    ; `rain_random` returns with a 16-bit A and does not touch X.
    jsr rain_random
    sep #$20
.a8
    cmp #RAIN_BORN
    bcs next
    lda #RAIN_LIFE
    sta f:RAIN_L + 2, x
    jsr rain_random
    sep #$20
.a8
    sta f:RAIN_L, x
    jsr rain_random
    sep #$20
.a8
    sta f:RAIN_L + 1, x
next:
    inx
    inx
    inx
    dec comp_col
    bne drop
    rep #$20
.a16
    lda comp_mask
    sta f:WEATHER_L + 3         ; the randomness, back in its place
    sep #$20
.a8
    rts
.endproc

; One half of a drop, A (eight bits) its Y on screen: an object at Y, unless
; it is below the screen, with `comp_dup`'s X and Y and `comp_dup + 2`'s tile
; and attributes, each pair in one store. Its two bits in the small table are
; both zero: `push_high`, and the byte out when its four objects are in.
.macro rain_half
.local sees, past
    cmp #224
    bcc sees
    cmp #248
    bcc past                    ; below; from 248 it peeks in from the top
sees:
    rep #$20
.a16
    cpy #128 * 4
    bcs full
    lda comp_dup
    sta oam, y
    lda comp_dup + 2
    sta oam + 2, y
    iny
    iny
    iny
    iny
    sep #$20
.a8
    lsr high_acc
    lsr high_acc
    tya
    and #$0C
    bne past
    phx
    jsr store_high
    plx
past:
.endmacro

; The drops in OAM: two 8x8 objects per live drop, with priority 2, after
; every character and until the OAM fills up: when a screen asks for more than
; the 128, what is left out is drops, never a character. A map with no room
; for their colors has `M_RAIN_BASE` at zero and draws no rain.
;
; **And yet in front of the characters**, as RM2k draws the weather over the
; events (`Priority_Weather`): the PPU is told that the first object, the one
; in front of all, is the first drop —its priority rotation, `OAM_FIRST`—, and
; from the last it goes on with object 0, the characters. Writing them first in
; the table would give the drops the room, and holding room back for the
; characters would take knowing how many they are before drawing them. taro's,
; 2026-12-21, in the task
; `the-rain-is-the-first-to-go-when-a-screen-runs-out-of-objects`.
;
; Not while the timer, the message's arrow, the counter, a picture or a battle
; animation is drawn, which RM2k draws over the weather and here go first in
; the table —`OAM_FRONT`—: then the drops go behind everything, as they always
; did until then.
;
; It does not go through `emit_object`, which for 150 objects was more than
; half a screen: a drop's X always stays between 0 and 255 —the ninth bit and
; the size are zero—, so it is written directly. X is the drop and Y the
; object.
.proc rain_oam
.a8
.i16
    lda f:WEATHER_L + 2         ; the weather first: it seldom rains
    bne raining
    rts
raining:
    sta comp_col                ; how many
    ldx map_ofs
    lda f:map_table + M_RAIN_BASE, x
    ora f:map_table + M_RAIN_BASE + 1, x
    bne has
    rts
has:
    rep #$20
.a16
    lda f:map_table + M_RAIN_BASE, x
    sta comp_base               ; the first tile
    sep #$20
.a8
    ; vhoopppN: priority 2 and the drops' palette; the ninth bit goes apart.
    lda f:map_table + M_RAIN_PAL, x
    and #$07
    asl a
    ora #$20
    sta comp_color
    ; A step up in mode 1, like every object: see `emit_object`.
.ifdef paint_table
    lda f:PAINT_ON
    bne rain_step
.endif
.ifdef shade_maps
    lda f:SHADE_ON              ; and a map with shades: see shade.s
    bne rain_shade_step
.endif
.ifdef ground4_maps
    lda f:GROUND4_ON            ; and one with its ground at 4 bits: pano.s
    bne rain_ground4_step
.endif
    lda f:PANO_ON
    cmp #1
    bne rain_priority
.ifdef paint_table
rain_step:
.endif
.ifdef shade_maps
rain_shade_step:
.endif
.ifdef ground4_maps
rain_ground4_step:
.endif
    lda #$10
    clc
    adc comp_color
    sta comp_color
rain_priority:
    ; An object's tile and attributes as one word: the tile's nine bits, and
    ; above them the palette and the priority. The ninth bit is bit 0 of the
    ; high byte, which `comp_color` leaves clear, so adding them is putting
    ; them together. A drop's is this plus its shade, and its bottom half's
    ; sixteen more, a row down.
    rep #$20
.a16
    lda comp_color
    and #$00FF
    xba
    clc
    adc comp_base
    sta comp_base
    ; Y is the object's place in the OAM, times four, for the whole loop;
    ; `oam_slot` gets it back at the end.
    lda oam_slot
    sta f:RAIN_FIRST
    asl a
    asl a
    tay
    sep #$20
.a8
    ldx #0
drop:
    lda f:RAIN_L + 2, x
    bne alive
    jmp next
alive:
    ; The shade: 0 with nine or more life, 1 with five or more, 2 otherwise.
    cmp #9
    bcs tone0
    cmp #5
    bcs tone1
    lda #2
    bra tone
tone0:
    lda #0
    bra tone
tone1:
    lda #1
tone:
    rep #$21                    ; and the carry clear for the `adc`
.a16
    and #$00FF
    adc comp_base
    sta comp_dup + 2            ; its top half's tile and attributes
    sep #$20
.a8
    ; On screen: minus the map's scroll, in eight bits.
    lda f:RAIN_L, x
    sec
    sbc screen_x
    sta comp_dup
    lda f:RAIN_L + 1, x
    sec
    sbc camera_y
    sta comp_dup + 1
    rain_half
    ; The bottom half: eight lines down, and its tile a row down.
    lda comp_dup + 1
    clc
    adc #8
    sta comp_dup + 1
    rep #$21
.a16
    lda comp_dup + 2
    adc #16
    sta comp_dup + 2
    sep #$20
.a8
    lda comp_dup + 1
    rain_half
next:
    inx
    inx
    inx
    dec comp_col
    beq ready
    jmp drop
.a16
full:
    sep #$20
.a8
ready:
    rep #$20
.a16
    tya
    lsr a
    lsr a
    sta oam_slot
    cmp f:RAIN_FIRST
    beq behind                  ; not one went in
    lda OAM_FRONT - 1           ; its byte, on top
    and #$FF00
    bne behind
    lda f:RAIN_FIRST
    asl a                       ; below 256: they are 128
    sep #$20
.a8
    sta OAM_FIRST
behind:
    sep #$20
.a8
    rts
.endproc

.pushseg
.segment "FARBSS"
RAIN_FIRST: .res 2              ; the first drop's object, this frame's
.popseg


