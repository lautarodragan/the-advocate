.segment "CODE"
.a8
.i16

; --- the interpreter: pictures, animation and weather ----------------------
;
; Opcode handlers: the dispatch in `run_code`, in interpreter.s, jumps to
; each one with Y on its first operand, and each one goes back to the loop
; with `jmp run_code::other` or ends the frame with `rts`.

; The three of the pictures, which live in bank 1: see picture_far.s. None of
; them ends the frame: if the page waits for as long as a fade lasts, the
; compiler puts an OP_DELAY after it, same as for `FlashScreen` and the
; shake.
.proc op_picture
    jsl f:pic_show + FAST       ; see MEMSEL
    jmp run_code::other
.endproc

.proc op_picture_move
    jsl f:pic_move + FAST
    jmp run_code::other
.endproc

.proc op_picture_erase
    jsl f:pic_erase + FAST
    jmp run_code::other
.endproc

; And a common picture's, by its set: `picc_erase_set` in picture_common.s.
; A cartridge without common pictures never emits it, and does not pay
; these seven bytes of bank 0: it ends the page, as a reserved one.
.if ::PICTURE_SETS > 0
.proc op_picture_erase_set
    jsl f:picc_erase_set
    jmp run_code::other
.endproc
.else
op_picture_erase_set = page_ends
.endif

; And the big one's two, in the background layer: see big_picture.s.
; `OP_PICTURE_ERASE` takes it down too, with its slot.
.proc op_big_show
    jsl f:big_show + FAST
    jmp run_code::other
.endproc

.proc op_big_move
    jsl f:big_move + FAST
    jmp run_code::other
.endproc

; And a piece over it: `big_piece`, there too. A cartridge without them
; never emits it, and does not pay these seven bytes of bank 0.
.ifdef BIG_PIECE_COUNT
.proc op_big_piece
    jsl f:big_piece
    jmp run_code::other
.endproc
.else
op_big_piece = page_ends
.endif

; And its zoom, for one with a mode 7 texture: see big_picture_zoom.s.
.proc op_big_zoom
    jsl f:big_zoom + FAST
    jmp run_code::other
.endproc

; `OP_VEIL`: the body is `veil_op`, in veil.s, which reads its operands. A
; cartridge with no veil assembles none, and they are skipped here.
.proc op_veil
.ifdef veil_maps
    jsl f:veil_op
.else
    rep #$20
.a16
    tya
    clc
    adc #7                      ; kind, x, y, frames
    tay
    sep #$20
.a8
.endif
    jmp run_code::other
.endproc

; `OP_ANIMATION`: the RM2k animation number, what it is drawn on, how many
; entries, and the entries, which stay in the bytecode. See
; `compile_animation` in rm2k-snes-events' `compile.rs` and
; `battle_anim_tick`. The new one replaces whatever was running,
; and it costs no tick.
;
; The first two bytes are for the **drawing**, which runs on its own and lasts
; longer than the timeline: see `anim_drawing_start`.
.proc op_animation
    lda [code_ptr], y           ; the RM2k animation number
    sta temp
    iny
    lda [code_ptr], y           ; and what it goes on: $FF is the screen
    sta temp + 1
    iny
    phy
    jsl f:anim_drawing_start
    ply
    lda [code_ptr], y           ; how many
    sta f:ANIM_N
    iny
    rep #$20
.a16
    tya
    clc
    adc code_ptr
    sta f:ANIM_PTR              ; the first one, in the bytecode's bank
    sep #$20
.a8
    lda code_ptr + 2
    sta f:ANIM_PTR + 2
    lda #0
    sta f:ANIM_T
    lda f:ANIM_N
    rep #$20
.a16
    and #$00FF
    asl a
    asl a
    asl a                       ; eight bytes per entry
    sta temp
    tya
    clc
    adc temp
    tay
    sep #$20
.a8
    jmp run_code::other

.endproc

; `WeatherEffects`: the type and the strength. It costs no tick.
.proc op_weather
.a8
.i16
    lda [code_ptr], y
    sta temp
    iny
    lda [code_ptr], y
    sta temp + 1
    iny
.if ::DEBUG_SCREEN
    jsl f:dbg_weather_given   ; unless the debug screen forced it off
.endif
    phy
    jsr weather_set
    ply
    jmp run_code::other

.endproc

