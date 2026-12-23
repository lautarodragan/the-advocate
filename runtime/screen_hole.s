; --- A hole in the black: a picture that is the dark around a light ----------
;
; A picture of the whole screen, black, with a hole where the map is seen:
; Ib's candle, on map 122. As a big picture it hides the map, and through
; its hole there is only black (the task
; `ib-the-candle-s-circle-in-the-dark-room-is-black`). So it is not drawn:
; the converter keeps where its hole is, line by line —`hole_lines` in its
; pictures.rs—, **the PPU's window 2 takes that shape** by HDMA on channel 7,
; and the colour math's other half, the one that forces the screen black,
; does so outside it: the map, the layer above and every character at once,
; with nothing loaded and the map whole underneath. The table is the
; cartridge's: the picture does not move, so nothing is built.
;
; It is a big picture for the event compiler, with its number and its place
; in `big_table`, and `big_show` and `big_erase` hand it over here. It takes
; no layer, so **one may be up with a big picture**, over it or under it:
; `hole_seen`.
;
; **The message window is over it**, as RM2k draws it over the pictures: on
; its lines the math window is window 1 too, which is as wide as it, so
; nothing of it is black. Its masks say so, `MASK_WINDOW` in
; window_system.s, which channel 3 writes to WOBJSEL. A message without its
; frame opens its lines the same, to the map: its letters are BG2, and would
; be black.
;
; What is lost:
;
; * Its transparency: it is black, and RM2k's candle, at 5 %, lets the room
;   be guessed. The math forces black or adds, it does not take a twentieth.
; * What RM2k draws over the pictures and is not a message: the timer, the
;   weather, a picture of a higher number. They are black outside the hole.
; * While a band of BG2, a ShowWindow or a message without its frame over a
;   painting have the window's HDMA, the hole is not there, and the map is
;   seen whole.
; * A shadow with one up: both take window 2, and the hole wins.

.ifdef SCREEN_HOLES

BE_HOLE = BE_M7_TILES           ; long: its lines, `hole_table`'s

.pushseg
.segment "BSS"                  ; the vblank asks for both on every frame,
HOLE_NUM:  .res 1               ; in one word: its picture number, 0 for none
HOLE_LIT:  .res 1               ; and whether the last one left its channels on
.segment "FARBSS"
HOLE_AT:   .res 3               ; long: its lines
.popseg

.pushseg
.segment "FAR3"

; From `big_show`, with Y on its operands: if the picture is a hole, it is
; up, Y goes past them and the carry is set, with its number in A. If not,
; the carry is clear, Y as it was, and the hole of that number is gone:
; the picture takes its place. A8; clobbers X.
.proc hole_show
.a8
.i16
    iny
    rep #$20
.a16
    lda [code_ptr], y           ; the image
    asl a
    asl a
    asl a
    asl a
    asl a                       ; BIG_ENTRY bytes each, as `big_entry`
    tax
    dey
    lda f:big_table + BE_M7_BYTES, x
    cmp #BIG_HOLE
    beq hole
    sep #$20
.a8
    lda [code_ptr], y
    jsl hole_erase
    clc
    rtl
hole:
.a16
    lda f:big_table + BE_HOLE, x
    sta f:HOLE_AT
    sep #$20
.a8
    lda f:big_table + BE_HOLE + 2, x
    sta f:HOLE_AT + 2
    lda [code_ptr], y
    sta f:HOLE_NUM
    rep #$20
.a16
    tya
    clc
    adc #11                     ; its number, its image, its tone and its x
    tay
    sep #$20
.a8
    lda f:HOLE_NUM
    sec
    rtl
.endproc

; From `big_erase`: number A goes, if it is the hole. A8; keeps everything.
.proc hole_erase
.a8
    cmp f:HOLE_NUM
    bne other
    pha
    lda #0
    sta f:HOLE_NUM
    pla
other:
    rtl
.endproc

; The carry set if there is a hole and no big picture over it: one of a
; higher number, which RM2k draws over it. A8; clobbers A.
.proc hole_seen
.a8
    lda f:HOLE_NUM
    beq no
    lda f:BIG_FLAGS
    lsr a                       ; BIG_ON
    bcc yes
    lda f:HOLE_NUM
    cmp f:BIG_NUM
    rts
yes:
    sec
    rts
no:
    clc
    rts
.endproc

; From `pic_blend`, in the vblank, before anything else mixes: the screen
; black outside the math window, and the carry set; or the carry clear.
; **Only if the vblank before left the channels on**: without them the math
; window is nothing, and the whole screen would be black. So a hole starts
; a frame after its picture, and the frame a vblank ran out of room it stays
; as it was: `HOLE_LIT`, which the caller asks. A8.
.proc hole_blend
.a8
    jsr hole_seen
    bcc none
    lda #$70                    ; CGWSEL: black outside, and nothing mixes
    sta f:CGWSEL
    sec
    rtl
none:
    clc
    rtl
.endproc

; From `flush_video`, after `shadow_hdma` and before HDMAEN is written:
; channel 7 to window 2's edges, from the cartridge, and its bit added to A
; if a hole is seen. Called only with one up, or one that the last vblank
; left on. A8, keeps X and Y.
.proc hole_hdma
.a8
.i16
    pha
    jsr hole_seen
    bcc off
    lda msg_open
    beq channel
    ; Over a painting, a message without its frame takes channel 3 for
    ; BG12NBA —`msg_swap_build`—, and nobody says the math's windows.
    lda f:BBAD3
    cmp #<WOBJSEL
    bne off
channel:
    lda #$01                    ; two registers, one write each
    sta f:DMAP7
    lda #<WH2
    sta f:BBAD7
    rep #$20
.a16
    lda f:HOLE_AT
    sta f:A1T7L
    sep #$20
.a8
    lda f:HOLE_AT + 2
    sta f:A1B7
    lda #1
    sta f:HOLE_LIT
    pla
    ora #$80                    ; channel 7
    rtl
off:
    jsl hole_off
    pla
    rtl
.endproc

; No hole this frame: the math that `hole_blend` left is off now, before the
; window's channels are somebody else's. A8; clobbers A.
.proc hole_off
.a8
    lda f:HOLE_LIT
    beq done
    lda #0
    sta f:HOLE_LIT
    lda #$30                    ; color math off, as `ppu_reset` leaves it
    sta f:CGWSEL
done:
    rtl
.endproc

; From `flush_video` with no message window, after WOBJSEL is written:
; the math window is window 2, on every line. A8; clobbers A.
.proc hole_wobjsel
.a8
    lda f:HOLE_LIT
    beq done
    lda #$80
    sta f:WOBJSEL
done:
    rtl
.endproc

.popseg
.endif
