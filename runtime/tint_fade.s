; --- the screen tint's fade -----------------------------------------------------
;
; A `TintScreen` with a duration does not set the tint: it moves it there, a
; frame at a time. That is easyrpg's `Game_Screen::UpdateScreenEffects`,
; which each frame takes the current value `1 / time_left` of the way to the
; finish —`interpolate`—: after `k` of `N` frames, `from + (to - from) * k /
; N`, which is a straight line. Here each channel walks that line exactly,
; Bresenham's way: `v * N + acc = from * N + d * k`, with `0 <= acc < N`, so
; `v` is the floor of the exact value, as easyrpg's `(int)` is of its
; double, and on the last frame it is `to` with nothing left over. No
; division, and no product past sixteen bits: Sunset over Imdahl has a fade
; of thirty seconds, 1800 frames.
;
; It goes where `Game_Map::Update` puts `game_screen->Update()`: after the
; timers and before the foreground events —see the main loop in boot.s—, so
; the frame the page asks for it shows the old tint and the next one the
; first step, as in RM2k. The battle runs it in `ba_tone_tick`, as
; `Scene_Battle::Update` runs the screen's.
;
; What it costs is not this but what it asks for: a channel whose value
; changed sets `tint_pending`, and `event_tint` builds the tables and runs
; every colour of the map through them —`apply_tint`—, the same as a
; `TintScreen` without a duration, on every frame the tint moves. A fade
; that moves less than one unit per frame does not ask every frame.
;
; In `FAR4`, entered with `jsl` and without `+ FAST`. The values it moves
; are `tint_r`, `tint_g` and `tint_b` in the direct page and `tint_s` in
; `BSS`, read with `f:` so the data bank does not matter: the battle runs
; this with it at `$7E`.

.pushseg
.segment "FARBSS"
; One run, saved whole —see `save_table`—, so a game saved halfway through
; a fade goes on with it when loaded, as RM2k saves `tint_time_left` and the
; finish.
tint_fade:
tint_fade_left:  .res 2     ; frames still to go; 0, no fade
tint_fade_total: .res 2     ; N, the frames the whole fade takes
tint_fade_d:     .res 8     ; per channel, `to - from`, signed: r, g, b, sat
tint_fade_acc:   .res 8     ; per channel, what is left over: see above
tint_fade_to:    .res 8     ; per channel, where it goes: words, like the rest
TINT_FADE_BYTES = 28
.popseg
.assert tint_fade_d = tint_fade + 4 && tint_fade_to = tint_fade + 20, error, "the tint's fade is not one run of TINT_FADE_BYTES"

.pushseg
.segment "BSS"
tint_fade_tmp: .res 2       ; the channel's value while it is worked on
.popseg

.pushseg
.segment "FAR4"
.a8
.i16

; At boot: no fade. RAM starts with garbage, and a `tint_fade_left` of
; garbage would walk the screen to a garbage tint.
.proc tint_fade_clear
    lda #0
    sta f:tint_fade_left
    sta f:tint_fade_left + 1
    rtl
.endproc

; `OP_TINT`'s operands, from `op_tint` with Y on the first: the four values
; and the frames. Leaves Y past them. With zero frames the tint is set at
; once, and so it is when the debug screen has it forced off: the game's
; goes to `dbg_kept` settled, and there is nothing on screen to fade.
.proc tint_from_code
    ldx #0
operands:
    lda [code_ptr], y
    sta f:tint_fade_to, x
    lda #0
    sta f:tint_fade_to + 1, x
    iny
    inx
    inx
    cpx #8
    bne operands
    rep #$20
.a16
    lda [code_ptr], y
    iny
    iny
    sta f:tint_fade_total
    sta f:tint_fade_left
    lda f:tint_fade_total       ; again, for Z: the `iny`s set it from Y
    sep #$20
.a8
    beq at_once                 ; `sep` does not touch Z: this looks at the frames
.if ::DEBUG_SCREEN
    lda f:dbg_off
    lsr a                       ; DBG_OFF_TINT, into the carry
    bcs at_once
.endif
    ; `d` from where the tint is now, which may be halfway through another
    ; fade: easyrpg's `interpolate` starts from the current value too.
    phy
    ldx #0
    lda tint_r
    jsr start_channel
    lda tint_g
    jsr start_channel
    lda tint_b
    jsr start_channel
    lda f:tint_s
    jsr start_channel
    ply
    rtl

at_once:
    lda #0
    sta f:tint_fade_left
    sta f:tint_fade_left + 1
    lda f:tint_fade_to
    sta tint_r
    lda f:tint_fade_to + 2
    sta tint_g
    lda f:tint_fade_to + 4
    sta tint_b
    lda f:tint_fade_to + 6
    sta f:tint_s
.if ::DEBUG_SCREEN
    jsl f:dbg_tint_given        ; unless the debug screen forced it off
.endif
    ; The tint is not applied here: it is requested, and `event_tint`, after
    ; the interpreter, builds it into the shadow that `flush_video` uploads
    ; in the next vblank. See `op_tint`.
    lda #1
    sta tint_pending
    rtl
.endproc

; One channel's `d` and `acc`, with A its value now and X twice its index;
; leaves X on the next channel's.
.proc start_channel
.a8
.i16
    rep #$20
.a16
    and #$00FF                  ; the high byte of A is whatever was there
    sta tint_fade_tmp
    lda f:tint_fade_to, x
    sec
    sbc tint_fade_tmp           ; `to - from`
    sta f:tint_fade_d, x
    lda #0
    sta f:tint_fade_acc, x
    inx
    inx
    sep #$20
.a8
    rts
.endproc

; One frame of the fade, if there is one: from the main loop and from the
; battle's. Sets `tint_pending` if what is seen changes.
.proc tint_fade_tick
    rep #$20
.a16
    lda f:tint_fade_left
    bne going
    sep #$20
.a8
    rtl
.a16
going:
    dec a
    sta f:tint_fade_left
    sep #$20
.a8
.if ::DEBUG_SCREEN
    ; Forced off halfway: `dbg_tint_off` kept the tint it caught midway, and
    ; the game's is where the fade was going.
    lda f:dbg_off
    lsr a                       ; DBG_OFF_TINT, into the carry
    bcc not_forced
    lda f:tint_fade_to
    sta f:DBG_KEPT_TINT
    lda f:tint_fade_to + 2
    sta f:DBG_KEPT_TINT + 1
    lda f:tint_fade_to + 4
    sta f:DBG_KEPT_TINT + 2
    lda f:tint_fade_to + 6
    sta f:DBG_KEPT_TINT + 3
    lda #0
    sta f:tint_fade_left
    sta f:tint_fade_left + 1
    rtl
not_forced:
.endif
    ldx #0
    lda tint_r
    jsr step_channel
    sta tint_r
    lda tint_g
    jsr step_channel
    sta tint_g
    lda tint_b
    jsr step_channel
    sta tint_b
    lda f:tint_s
    jsr step_channel
    sta f:tint_s
    rtl
.endproc

; One step of one channel: A its value now and X twice its index, A its new
; value and X on the next channel's. If the value changes, `tint_pending`.
.proc step_channel
.a8
.i16
    rep #$20
.a16
    and #$00FF                  ; the high byte of A is whatever was there
    sta tint_fade_tmp
    tay                         ; the value, in Y while the remainder moves
    lda f:tint_fade_d, x
    bmi down
    clc
    adc f:tint_fade_acc, x
up:
    cmp f:tint_fade_total       ; under N + 200, and N under $8000: unsigned
    bcc store                   ; is right
    sbc f:tint_fade_total       ; the carry is set: `bcc` did not branch
    iny
    bra up
down:
    clc
    adc f:tint_fade_acc, x      ; over -200: signed
below:
    cmp #$0000                  ; the `adc`'s N would do, but not after `dey`
    bpl store
    clc
    adc f:tint_fade_total
    dey
    bra below
store:
    sta f:tint_fade_acc, x
    inx
    inx
    tya
    sep #$20
.a8
    cmp tint_fade_tmp
    beq same
    pha
    lda #1
    sta tint_pending
    pla
same:
    rts
.endproc

.popseg
