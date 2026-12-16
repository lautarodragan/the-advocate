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
; What it costs is not this but what it asks for: a step whose values
; changed has `event_tint` build the tables and run every colour of the map
; through them —`apply_tint`—, in two halves on two frames: see
; `tint_fade_tick`.
;
; In `FAR4`, entered with `jsl` and without `+ FAST`. Its state and the
; four values are low RAM —the direct page and `BSS`—, which every data bank
; this runs with sees: `$00`, `$80` and the battle's `$7E`.

.pushseg
.segment "BSS"
; One run, saved whole —see `save_table`—, so a game saved halfway through
; a fade goes on with it when loaded, as RM2k saves `tint_time_left` and the
; finish. In `BSS` and not in `FARBSS`, and as small as it is, because
; Desert Nightmare had four bytes of far RAM left on 2026-12-04, and
; `BSS` about sixty in every port.
tint_fade:
tint_fade_left:  .res 2     ; frames still to go; 0, no fade
tint_fade_total: .res 2     ; N, the frames the whole fade takes
tint_fade_acc:   .res 8     ; per channel, a word: what is left over
tint_fade_from:  .res 4     ; per channel, where it started: r, g, b, sat
tint_fade_to:    .res 4     ; and where it goes
TINT_FADE_BYTES = 20
; Which half of a fade's step `event_tint` does next: 1 the first, 2 the
; second, 0 none. Not saved: the load applies the tint whole.
tint_half: .res 1
.popseg
.assert tint_fade_acc = tint_fade + 4 && tint_fade_to = tint_fade + 16, error, "the tint's fade is not one run of TINT_FADE_BYTES"

.pushseg
.segment "FAR4"
.a8
.i16

; At boot: no fade. RAM starts with garbage, and a `tint_fade_left` of
; garbage would walk the screen to a garbage tint.
.proc tint_fade_clear
    stz tint_fade_left
    stz tint_fade_left + 1
    stz tint_half
    rtl
.endproc

; `OP_TINT`'s operands, from `op_tint` with Y on the first: the four values
; and the frames. Leaves Y past them. With zero frames the tint is set at
; once, and so it is when the debug screen has it forced off: the game's
; goes to `dbg_kept` settled, and there is nothing on screen to fade.
.proc tint_from_code
    ; Whether a fade is under way, before this one replaces it: `at_once`
    ; asks, and it waits on the stack until then.
    rep #$20
.a16
    lda tint_fade_left
    sep #$20
.a8
    ora tint_fade_left + 1
    ora tint_half
    pha
    ldx #0
operands:
    lda [code_ptr], y
    sta tint_fade_to, x
    iny
    inx
    cpx #4
    bne operands
    rep #$20
.a16
    lda [code_ptr], y
    iny
    iny
    sta tint_fade_total
    sta tint_fade_left
    stz tint_fade_acc           ; whether it fades or not: nothing left over
    stz tint_fade_acc + 2
    stz tint_fade_acc + 4
    stz tint_fade_acc + 6
    lda tint_fade_total         ; again, for Z: the `iny`s set it from Y
    sep #$20
.a8
    beq at_once                 ; `sep` does not touch Z: this looks at the frames
.if ::DEBUG_SCREEN
    lda f:dbg_off
    lsr a                       ; DBG_OFF_TINT, into the carry
    bcs at_once
.endif
    ; From where the tint is now, which may be halfway through another
    ; fade: easyrpg's `interpolate` starts from the current value too.
    lda tint_r
    sta tint_fade_from
    lda tint_g
    sta tint_fade_from + 1
    lda tint_b
    sta tint_fade_from + 2
    lda tint_s
    sta tint_fade_from + 3
    pla                         ; whether one was under way: this one goes on
    rtl

at_once:
    ; **A tint to the values already in place costs nothing**: RM2k sets the
    ; same target, and nothing is seen. LISA: The First's map 1 asks for the
    ; same one on every frame from a parallel page, and rebuilding every
    ; palette for it took three frames a tick (tasks/a-tint-asked-for-
    ; again-every-frame-costs-three-frames.md). So the live tint goes on the
    ; stack, and is compared after `dbg_tint_given`, which may leave the
    ; screen neutral: forced off, what counts is what is shown. With a fade
    ; under way it is requested all the same: its palettes may be a half
    ; behind the values, and the whole build catches them up. A request
    ; already pending —a load, a panorama, the sandstorm— is not taken back.
    lda tint_s
    pha
    lda tint_b
    pha
    lda tint_g
    pha
    lda tint_r
    pha
    stz tint_fade_left
    stz tint_fade_left + 1
    lda tint_fade_to
    sta tint_r
    lda tint_fade_to + 1
    sta tint_g
    lda tint_fade_to + 2
    sta tint_b
    lda tint_fade_to + 3
    sta tint_s
.if ::DEBUG_SCREEN
    jsl f:dbg_tint_given        ; unless the debug screen forced it off
.endif
    ; The tint is not applied here: it is requested, and `event_tint`, after
    ; the interpreter, builds it into the shadow that `flush_video` uploads
    ; in the next vblank. See `op_tint`.
    lda tint_r
    cmp 1, s
    bne changed
    lda tint_g
    cmp 2, s
    bne changed
    lda tint_b
    cmp 3, s
    bne changed
    lda tint_s
    cmp 4, s
    bne changed
    lda 5, s                    ; a fade under way
    beq same
changed:
    lda #1
    sta tint_pending
same:
    pla                         ; the live tint, and the fade's flag
    pla
    pla
    pla
    pla
    rtl
.endproc

; One frame of the fade, if there is one: from the main loop and from the
; battle's.
;
; **The tint moves every other frame**, two steps at a time: on the odd
; frames of the fade —counted from its first, the frame after the page asks
; for it— the values go to the next even step, and `tint_half` asks
; `event_tint` for the first half of the palettes; on the even frames
; nothing moves and `event_tint` does the second half, which uploads it. So
; what is seen is the line at steps 2, 4, 6…, each on the frame RM2k shows
; it, and the target on the frame RM2k reaches it: a fade's frames are
; always an even count, six per tenth. Both halves at once do not fit in a
; frame on a third of A Blurred Line's maps with a fade —`apply_tint`, 101
; to 300 lines—, and the fade ran at half speed there; taro's choice, on
; 2026-12-05, against every frame exact. The battle builds its smaller
; palette whole, on the same odd frames.
.proc tint_fade_tick
    rep #$20
.a16
    lda tint_fade_left
    bne going
    sep #$20
.a8
    rtl
.a16
going:
    dec a
    sta tint_fade_left
    lda tint_fade_total
    sec
    sbc tint_fade_left          ; k, this frame's step
    lsr a                       ; odd, into the carry
    sep #$20
.a8
    bcs odd
    rtl                         ; even: the second half, if any, is
odd:                            ; `event_tint`'s
.if ::DEBUG_SCREEN
    ; Forced off halfway: `dbg_tint_off` kept the tint it caught midway, and
    ; the game's is where the fade was going.
    lda f:dbg_off
    lsr a                       ; DBG_OFF_TINT, into the carry
    bcc not_forced
    ldx #3
kept:
    lda tint_fade_to, x
    sta f:DBG_KEPT_TINT, x
    dex
    bpl kept
    stz tint_fade_left
    stz tint_fade_left + 1
    rtl
not_forced:
.endif
    jsr step_all                ; step k
    rep #$20
.a16
    lda tint_fade_left
    sep #$20
.a8
    beq done                    ; an odd count's last: nothing past it
    jsr step_all                ; and k + 1, which is what is shown
done:
    rtl
.endproc

; The four values one step on, asking for the first half if one changed.
.proc step_all
.a8
.i16
    ldx #0
    lda tint_r
    jsr step_channel
    cmp tint_r
    beq same_r
    sta tint_r
    jsr changed
same_r:
    lda tint_g
    jsr step_channel
    cmp tint_g
    beq same_g
    sta tint_g
    jsr changed
same_g:
    lda tint_b
    jsr step_channel
    cmp tint_b
    beq same_b
    sta tint_b
    jsr changed
same_b:
    lda tint_s
    jsr step_channel
    cmp tint_s
    beq same_s
    sta tint_s
    jsr changed
same_s:
    rts
.endproc

; A value moved: the first half is due. Keeps A.
.proc changed
    pha
    lda #1
    sta tint_half
    pla
    rts
.endproc

; One step of one channel: A its value now and X its index, A its new value
; and X the next channel's. The remainder walks Bresenham's way: `v * N +
; acc = from * N + d * k`, with `0 <= acc < N`.
.proc step_channel
.a8
.i16
    rep #$20
.a16
    and #$00FF                  ; the high byte of A is whatever was there
    tay                         ; the value, in Y while the remainder moves
    lda tint_fade_from, x
    and #$00FF
    pha
    lda tint_fade_to, x
    and #$00FF
    sec
    sbc 1, s                    ; d = to - from, from -200 to 200
    sta 1, s
    txa
    asl a
    tax                         ; two bytes per channel's remainder
    lda 1, s
    bmi down
    clc
    adc tint_fade_acc, x
up:
    cmp tint_fade_total         ; under N + 200, and N under $8000: unsigned
    bcc store                   ; is right
    sbc tint_fade_total         ; the carry is set: `bcc` did not branch
    iny
    bra up
down:
    clc
    adc tint_fade_acc, x        ; over -200: signed
below:
    cmp #$0000                  ; the `adc`'s N would do, but not after `dey`
    bpl store
    clc
    adc tint_fade_total
    dey
    bra below
store:
    sta tint_fade_acc, x
    pla                         ; d, done with
    txa
    lsr a
    inc a
    tax                         ; the next channel
    tya
    sep #$20
.a8
    rts
.endproc

.popseg
