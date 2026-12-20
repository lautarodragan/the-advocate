.segment "FAR"
.a8
.i16

; What `cache_was_note` keeps: four bytes a row —its event, or $FF in a
; free one, the key it showed, its attributes, and whether it was shown
; since the last `cache_age`: noted, or drawn by `cache_was_draw`—. See "a
; still one whose look changes" below.
CACHE_WAS_MAX = 4
CACHE_WAS_SIZE = 4
.pushseg
.segment "FARBSS"
CACHE_WAS: .res CACHE_WAS_SIZE * CACHE_WAS_MAX
.popseg

; --- a cache of slots -----------------------------------------------------------
;
; Every other map gives each event drawn a VRAM slot for the whole map: the
; walking ones one each, the still ones one per pose. A map with a crowd
; —ABL's farm, 127: twenty-nine people on one screen, and fifteen more in
; the next scene— asks for more slots than the bank has even with the still
; ones taking turns (shared_poses.s). In such a map, and only there, nobody
; owns a slot: an event asks for one when `place_npc` is about to draw it,
; and the console uploads its pose there with `vram_queue`, like every
; hot-swapped pose. Which maps, and how many slots, Wally decides:
; `sprites::cache`.
;
; What a slot holds is its key:
;
;   0 to 127    a still pose, which every still event showing it shares.
;               The row carries it in its tile byte (+6), and so do the
;               pages of the ones that change graphic; the cartridge's
;               `cache_data` says where its pose is in `npc_poses`
;   128 + e     event e's own: it walks or animates in place, and changes
;               pose by itself through `upload_npc_pose`, which asks
;               `cache_dest` where its slot is. The still ones that animate
;               with it —its twins, `animates_with` in Wally— ask for this
;               same key, which their rows carry in the tile byte: whichever
;               comes into view first gets the slot and uploads its column,
;               and from then on e keeps it up to date, even out of view
;   $FF         nothing
;
; A slot is free when nobody drew it in the last two frames: every frame
; `build_oam` ages them all —`cache_age`—, and drawing one brings its age
; back to 0. Of the free ones, the one drawn longest ago goes. That is the
; margin: one that steps out of view and back finds its pose still up,
; unless the cache needed the slot meanwhile; and one that left this frame
; is not taken from under it by one drawn before it in the same pass.
;
; **If the cache is full** —every slot was drawn this frame or the last— the
; one asking is not drawn, and asks again next frame: it waits for someone to
; leave the screen, or for one drawn to be further from the hero than it.
; It never hangs, and who waits is the furthest from the hero: see "who
; waits", at the end. Wally warns when the events'
; starting places can put more on screen than the cache has; in ABL's farm
; they cannot, because its two crowds are never there together.
;
; A row that gets a slot is not drawn in the frame that queues its pose but
; in the next, with the pose up, like shared_poses.s; and the first frame of
; a map goes through `build_oam_settled`, which uploads with the screen off
; until nobody is missing. A still one facing the hero is drawn from the
; turn slot and does not ask; one that walks turns in its own: see
; `turn_fire`.
;
; **But a still one whose look changes on screen keeps its old one meanwhile**:
; a page that gives it another graphic —`page_graphic`— or a route that
; turns it —`still_turn`— hands it a key that is not up, and waiting for it
; with nothing drawn took the row off the screen for that frame, two when a
; tick lasts two. RM2k changes it at once. Desert Nightmare's trash can by
; the motel, on map 2, is two events whose page goes from the closed can to
; the open one when it opens: the closed lid went missing for two frames
; before the open can showed. So `cache_was_note` keeps, for the rows that
; were drawn, the key and attributes they showed, and if their new pose is
; not up `cache_was_draw` draws the old one, which is still in its slot: it
; was drawn last frame, so no one could take that slot, and drawing it keeps
; it so. **It is kept for as long as the row waits**, not for a frame: a row
; that finds the cache full waits more than one. The two cans left of the
; motel's door open with two lids above them, four new looks at once, and
; with room for three the last can lost its old look after a frame and
; waited two more with nothing drawn, until its own old slot aged out
; (taro's second report). `cache_age` forgets a kept look on the first
; frame that did not draw it: the row showed its new one, or left the view.
;
; And waiting on a full cache while holding the old slot would wait for
; ever if no one else left: so a row in that case **takes its old slot for
; the new pose** —`cache_was_own`—, if no one drew that slot yet in this
; pass, and is drawn from it at once, the new pose going up in the vblank
; that shows it, with the attributes it had for that frame. What it does
; not cover: a row whose look changes in the same tick it comes into view,
; which has no old look in any slot, or whose old key someone else queued
; that same frame, which is shown before it is up; a row further on in the
; pass that shows the same still pose as the one taking its old slot, which
; loses it and waits; and more than `CACHE_WAS_MAX` rows changing at once,
; the rest of which wait with nothing drawn.
;
; Whether the map has a cache is bit 7 of `SHARE_N`, so that `place_npc`
; looks at a single byte for both: no map has both, because the cache is
; what is left when taking turns is not enough.

; From `load_sprite`, after `share_load`: the loaded map's cache, and nobody
; holds anything.
;
; Unless it is the same map that comes back, after a battle or a big picture
; —`npc_poses_forget` goes before `load_sprite` there, and has marked
; `rows_owed`—: then what each slot held stays noted, and `cache_back` uploads
; it again. So the map comes back with who was on it, and in one pass of
; `build_oam`: with the slots empty it took one per slot handed to a nearer row
; —see "who waits"—, twelve more frames of black on The Longing Ribbon's
; waterfall, forty-three rows for eleven slots.
.proc cache_load
.a8
.i16
    rep #$20
.a16
    lda map_current
    asl a
    tax
    lda f:cache_maps, x
    sta f:CACHE_REC
    tax
    sep #$20
.a8
    cpx #0
    beq none                    ; this map has no cache
    lda f:cache_data, x         ; how many slots
    sta f:CACHE_N
    lda #$80
    sta f:SHARE_N               ; `place_npc` asks the cache
    jsr cache_was_forget
    lda f:rows_owed
    bne none                    ; the map that was: what its slots held
    lda #$FF
    ldx #CACHE_MAX - 1
slots:
    sta f:CACHE_KEY, x
    sta f:CACHE_AGE, x          ; nobody drew it for ages
    dex
    bpl slots
    ldx #EV_MAX - 1
events:
    sta f:CACHE_EV, x
    dex
    bpl events
none:
    rtl
.endproc

.pushseg
.segment "FAR4"
; What slot A of the cache held before a battle or a big picture took it, from
; `poses_back`: carry set with its pose in `vq_src` and `vq_dest`, for
; `vram_queue`, whose queue is empty. Carry clear if it held nothing, or the
; own pose of an event that has no row. X and Y are lost.
.proc cache_back
.a8
.i16
    sta f:CACHE_T_SLOT
    rep #$20
.a16
    and #$00FF
    tax
    sep #$20
.a8
    lda f:CACHE_KEY, x
    cmp #$FF
    beq nothing
    sta f:CACHE_T_KEY
    bpl still                   ; the key alone says which pose
    and #$7F
    sta f:CACHE_T_EV
    phx
    jsl f:event_npc_far
    plx
    cpy #$FFFF
    beq gone
    rep #$20
.a16
    tya
    sta f:CACHE_T_ROW
    sep #$20
.a8
    lda f:CACHE_T_SLOT
    jsl f:cache_upload + FAST
    jsl f:cache_took + FAST     ; the pose is up, and its row's: not owed
    sec
    rtl
still:
    lda f:CACHE_T_SLOT
    jsl f:cache_upload + FAST
    sec
    rtl
gone:
    lda #$FF
    sta f:CACHE_KEY, x
nothing:
    clc
    rtl
.endproc

; And from `build_oam_settled` right after, instead of `cache_settle`: the
; slots are whose they were, and not free. With all of them free, a row that
; waited took one before its own asked for it, and it all had to be settled
; again, a slot a pass. Who changed places meanwhile is seen all the same: this
; first pass measures, and one that waits with a slot nobody drew gets another
; —`cache_settled`—.
.proc cache_kept
.a8
.i16
    jsl f:cache_waits_forget
    rep #$20
.a16
    lda f:CACHE_N
    and #$00FF
    tax
    sep #$20
.a8
    bra test
each:
    lda #0
    sta f:CACHE_AGE, x
    dec a
    sta f:CACHE_DIST, x
test:
    dex
    bpl each
    lda #1
    sta f:CACHE_MEASURE
    rtl
.endproc
.popseg

; Every slot free, keeping what it holds: from `build_oam_settled`, before a
; frame that draws the screen anew —entering the map, a teleport within it—;
; after a battle or a big picture it is `cache_kept`. What the last frame drew is no reason to keep
; a slot from whoever is on screen now, and without this the settled frame
; ended with some rows waiting: everything drawn just before the teleport
; was too recent to be taken.
.proc cache_settle
.a8
.i16
    jsr cache_last
    lda #$FF
old:
    sta f:CACHE_AGE, x
    dex
    bpl old
    jsl f:cache_waits_forget    ; and who waited: the screen is another,
                                ; and a map's first frame always comes here
    rtl
.endproc

; One frame older, every slot: from `build_oam`, before drawing. $FF stays.
.proc cache_age
.a8
.i16
    rep #$20
.a16
    lda f:CACHE_N
    and #$00FF
    dec a
    tax
    sep #$20
.a8
older:
    lda f:CACHE_AGE, x
    inc a
    beq keep                    ; it was $FF
    sta f:CACHE_AGE, x
keep:
    dex
    bpl older
    ; And the old looks `cache_was_note` kept: one that was not shown since
    ; the last frame is forgotten —its row showed its new look, or nothing—,
    ; and the rest have to be shown again in this one to stay.
    ldx #CACHE_WAS_SIZE * (CACHE_WAS_MAX - 1)
was:
    lda f:CACHE_WAS + 3, x
    bne shown
    lda #$FF
    sta f:CACHE_WAS, x
shown:
    lda #0
    sta f:CACHE_WAS + 3, x
    dex
    dex
    dex
    dex
    bpl was
    rtl
.endproc

; Forgets every old look `cache_was_note` kept. X is lost.
.proc cache_was_forget
.a8
.i16
    ldx #CACHE_WAS_SIZE * (CACHE_WAS_MAX - 1)
free:
    lda #$FF
    sta f:CACHE_WAS, x
    lda #0
    sta f:CACHE_WAS + 3, x
    dex
    dex
    dex
    dex
    bpl free
    rts
.endproc

; Row Y's look is about to become key A: from `page_graphic` and
; `still_turn`, before they write it, in any map. In a map with a cache, if
; the row is drawn and its key changes, what it shows now is kept for
; `cache_was_draw`. The one facing the hero is left out: its tile byte is
; the turn slot's, not a key. Keeps A, X and Y.
.proc cache_was_note
.a8
.i16
    pha
    phx
    sta f:CACHE_T_KEY           ; the new key: nobody's until `cache_want`
    lda f:SHARE_N
    bpl done                    ; no cache
    lda npc_buf + 14, y
    dec a                       ; drawn: as `build_oam` looks at it
    cmp #(TRANSP_HIDDEN * 2)
    bcs done
    lda npc_buf + 6, y
    cmp f:CACHE_T_KEY
    beq done                    ; the same key: its slot is up
    lda npc_buf + 8, y
    cmp f:TURN_EV
    beq done
.ifdef posed_stills
    lda npc_buf + 7, y          ; nor one drawn into the background: posed.s
    and #$30
    cmp #$30
    beq done
.endif
.ifdef tiled_rows
    lda npc_buf + 7, y          ; nor one drawn with a tile, whose tile byte
    bmi done                    ; is its look: tiled_rows.s
.endif
    ; A row whose look changes again while it still shows the kept one
    ; —noted this frame, or drawn by the last— keeps that one: it is the one
    ; on screen. If the last frame did not draw it, the row showed its own.
    lda npc_buf + 8, y
    ldx #CACHE_WAS_SIZE * (CACHE_WAS_MAX - 1)
seen:
    cmp f:CACHE_WAS, x
    beq again
    dex
    dex
    dex
    dex
    bpl seen
    ldx #CACHE_WAS_SIZE * (CACHE_WAS_MAX - 1)
free:
    lda f:CACHE_WAS, x
    cmp #$FF
    beq take
    dex
    dex
    dex
    dex
    bpl free
    bra done                    ; full: this one waits with nothing drawn
again:
    lda f:CACHE_WAS + 3, x
    bne done
take:
    lda npc_buf + 8, y
    sta f:CACHE_WAS, x
    lda npc_buf + 6, y
    sta f:CACHE_WAS + 1, x
    lda npc_buf + 7, y
    sta f:CACHE_WAS + 2, x
    lda #1
    sta f:CACHE_WAS + 3, x      ; on screen until a frame does not draw it
done:
    plx
    pla
    rtl
.endproc

; Row `CACHE_T_ROW`, which `cache_want` did not draw: carry clear if it is
; drawn with the look `cache_was_note` kept for it, `obj_tile` and
; `obj_attr` set, and its slot and the look kept for the frame; carry set if
; it has none, or no slot holds it any more. From `place_npc`.
.proc cache_was_draw
.a8
.i16
    jsr cache_was_find
    bcc found
    rtl
found:
    phx
    lda f:CACHE_WAS + 2, x
    sta temp + 1                ; its attributes
    lda f:CACHE_WAS + 1, x
    sta temp                    ; and its key
    jsr cache_last
seek:
    lda f:CACHE_KEY, x
    cmp temp
    beq up
    dex
    bpl seek
    plx
    sec                         ; no slot holds it
    rtl
up:
    lda #0
    sta f:CACHE_AGE, x          ; drawn: nobody takes it this frame
    jsr cache_tile
.a16
    sta temp + 2
    sep #$20
.a8
    lda temp + 2
    sta obj_tile
    lda temp + 3
    and #$01                    ; bit 8 of the tile lives in the attributes
    sta obj_attr
    lda temp + 1
    and #$FE
    ora obj_attr
    sta obj_attr
    plx
    lda #1
    sta f:CACHE_WAS + 3, x      ; shown: kept for the next frame
    clc
    rtl
.endproc

; X: the entry `cache_was_note` kept for row `CACHE_T_ROW`, carry clear; or
; carry set if it has none. Y is the row.
.proc cache_was_find
.a8
.i16
    rep #$20
.a16
    lda f:CACHE_T_ROW
    tay
    sep #$20
.a8
    lda npc_buf + 8, y          ; its event: `CACHE_T_EV` is a twin's by now
    ldx #CACHE_WAS_SIZE * (CACHE_WAS_MAX - 1)
find:
    cmp f:CACHE_WAS, x
    beq found
    dex
    dex
    dex
    dex
    bpl find
    sec
    rts
found:
    clc
    rts
.endproc

; From `cache_want`, with the cache full: row `CACHE_T_ROW` takes the slot
; of the look `cache_was_note` kept for it, for its new still pose. Carry
; clear and A the slot, whose pose goes up now. Carry set if it has no kept
; look, or no slot holds it; or someone already drew that slot in this pass
; —a row showing the same still pose, which would lose it in the middle of
; the frame—; or either key is not a still pose —a walking one's slot is
; shared with whoever animates with it—; or the queue has no room, and then
; it is drawn with the kept look and tries again next frame. The kept
; look's key becomes the new one, so `cache_was_draw` draws the row from
; that slot on this same frame, with the attributes it had: the pose goes
; up in the vblank that shows it.
.proc cache_was_own
.a8
.i16
    lda f:CACHE_T_KEY
    bmi no
    lda vq_n
    cmp #VQ_MAX - 1
    bcs no                      ; `vram_queue` would refuse it
    jsr cache_was_find
    bcs no
    lda f:CACHE_WAS + 1, x
    bmi no
    sta temp
    phx
    jsr cache_last
seek:
    lda f:CACHE_KEY, x
    cmp temp
    beq up
    dex
    bpl seek
    plx
no:
    sec
    rts
up:
    lda f:CACHE_AGE, x
    beq drawn                   ; someone drew it in this pass
    txa
    sta f:CACHE_T_SLOT
    plx
    lda f:CACHE_T_KEY
    sta f:CACHE_WAS + 1, x
    lda f:CACHE_T_SLOT
    clc
    rts
drawn:
    plx
    sec
    rts
.endproc

; Row X, about to be drawn in a map with a cache. Carry clear: it is drawn,
; with `obj_tile` and `obj_attr` already set. Carry set and A zero: it is not
; drawn this frame —the cache is full—. Carry set and A not zero: its pose
; goes up first —`vq_src` and `vq_dest` ready for `vram_queue`, and
; `cache_took` if it got in— and it is drawn from the next frame on.
.proc cache_want
.a8
.i16
    rep #$20
.a16
    txa
    sta f:CACHE_T_ROW
    sep #$20
.a8
    txy                         ; Y: the row, until the upload
    lda npc_buf + 8, y          ; its event
    sta f:CACHE_T_EV
    ; The one facing the hero is in the turn slot, which its row points at,
    ; if it is a still one: one that walks or animates turns in its own
    ; slot —`turn_apply`—, and its row's tile is nobody's. Taking it drew
    ; Arden as the hero on map 38: tile 0 is his.
    cmp f:TURN_EV
    bne asks
    lda npc_buf + 9, y
    cmp #NPC_STILL
    bne asks
    lda npc_buf + 6, y
    sta obj_tile
    lda npc_buf + 7, y
    sta obj_attr
    clc
    rtl
asks:
    ; What it asks for: the still pose its row carries, or its own, or a
    ; twin's, which its row carries like a still pose.
    lda npc_buf + 9, y
    cmp #NPC_STILL
    beq still
    lda npc_buf + 6, y
    bmi keyed                   ; a twin's: 128 plus the one it animates with
    lda npc_buf + 8, y
    ora #$80
    bra keyed
still:
    lda npc_buf + 6, y
keyed:
    sta f:CACHE_T_KEY
    ; The slot it had, if it still holds that.
    jsr cache_event_x
    lda f:CACHE_EV, x
    cmp #$FF
    beq seek
    jsr cache_a_to_x
    lda f:CACHE_KEY, x
    cmp f:CACHE_T_KEY
    beq drawn
seek:
    ; A key someone else already has up: a still pose, or a twin's slot.
    jsr cache_last
seek_one:
    lda f:CACHE_KEY, x
    cmp f:CACHE_T_KEY
    beq found
    dex
    bpl seek_one
evict:
    ; The free one drawn longest ago: two frames or more.
    lda #1
    sta f:CACHE_T_AGE
    lda #$FF
    sta f:CACHE_T_SLOT
    jsr cache_last
oldest:
    lda f:CACHE_AGE, x
    cmp f:CACHE_T_AGE
    bcc younger
    beq younger
    sta f:CACHE_T_AGE
    txa
    sta f:CACHE_T_SLOT
younger:
    dex
    bpl oldest
    lda f:CACHE_T_SLOT
    cmp #$FF
    bne upload
    ; Full: the row a slot was reserved for takes it —see "who waits"—; a
    ; row whose look changed on screen takes the slot of the one it had; and
    ; the rest wait.
    jsl f:cache_reserved_mine
    bcc upload
    jsr cache_was_own
    bcc upload
waits:
    jsl f:cache_waited          ; who waits nearest to the hero: "who waits"
    lda #0
    sec
    rtl

found:
    ; It is its slot from now on.
    txa
    pha
    jsr cache_event_x
    pla
    sta f:CACHE_EV, x
    jsr cache_a_to_x
drawn:
    ; Unless the slot is reserved for a row that waited nearer to the hero,
    ; and then this one waits: see "who waits".
    jsl f:cache_drawn
    bcs waits
    ; Drawn: its age back to 0, and its tile with the row's attributes.
    lda #0
    sta f:CACHE_AGE, x
    jsr cache_tile
.a16
    sta temp
    lda f:CACHE_T_ROW
    tax                         ; X as it came
    sep #$20
.a8
    lda temp
    sta obj_tile
    lda temp + 1
    and #$01                    ; bit 8 of the tile lives in the attributes
    sta obj_attr
    lda npc_buf + 7, x
    and #$FE
    ora obj_attr
    sta obj_attr
    clc
    rtl

upload:
::cache_upload:                 ; and `cache_back`, with slot A, its key in
                                ; `CACHE_T_KEY` and its row in `CACHE_T_ROW`
    ; Where it goes: the slot's tile times sixteen words from the sprites'
    ; base, which is the map's.
    jsr cache_a_to_x
    jsr cache_tile
.a16
    asl a
    asl a
    asl a
    asl a
    ldx map_ofs
    clc
    adc f:map_table + M_VRAM_SPRITE, x
    sta vq_dest
    sep #$20
.a8
    ; And where it comes from: its place in `npc_poses`, (k * 12 + pose) * 3.
    lda f:CACHE_T_KEY
    bmi own
    rep #$20
.a16
    and #$00FF
    asl a
    sta temp
    lda f:CACHE_REC
    tax
    lda f:cache_data + 1, x     ; where the map's still poses start
    clc
    adc temp
    tax
    lda f:cache_data, x
    bra source
.a8
own:
    ; Its pose is the one its row last asked for; a row nobody refreshed
    ; since the map loaded faces where its page says, standing.
    rep #$20
.a16
    lda f:CACHE_T_ROW
    tax
    sep #$20
.a8
    lda npc_buf + 12, x
    cmp #$FF
    beq unknown
    and #<~POSE_OWED
    bra with_pose
unknown:
    lda npc_buf + 10, x
    sta temp
    asl a
    clc
    adc temp                    ; the direction times three
    inc a                       ; the middle column
with_pose:
    sta f:CACHE_T_POSE
    rep #$20
.a16
    and #$00FF
    sta temp
    asl a
    clc
    adc temp                    ; the pose times three
    sta temp
    lda npc_buf + 9, x
    and #$00FF
    asl a
    asl a                       ; times four
    sta temp + 2
    asl a
    asl a
    asl a                       ; times thirty-two
    clc
    adc temp + 2                ; thirty-six per character
    clc
    adc temp
source:
.a16
    tay
    lda [poses_ptr], y
    sta vq_src
    sep #$20
.a8
    iny
    iny
    lda [poses_ptr], y
    sta vq_src + 2
    rep #$20
.a16
    lda f:CACHE_T_ROW
    tax                         ; X as it came
    sep #$20
.a8
    lda #1
    sec
    rtl
.endproc

; The pose `cache_want` asked for got into the queue: the slot holds it from
; the next vblank on, and it is the row's.
.proc cache_took
.a8
.i16
    lda f:CACHE_T_SLOT
    jsr cache_a_to_x
    lda f:CACHE_T_KEY
    sta f:CACHE_KEY, x
    lda #0
    sta f:CACHE_AGE, x
    jsl f:cache_handed          ; the slot is the row's, reserved or not
    jsr cache_event_x
    lda f:CACHE_T_SLOT
    sta f:CACHE_EV, x
    lda f:CACHE_T_KEY
    bpl ready
    ; A twin's is also the slot of the one it animates with, whose uploads
    ; keep it up to date: see `cache_dest`.
    and #$7F
    cmp f:CACHE_T_EV
    beq own
    sta f:CACHE_T_EV
    jsr cache_event_x
    lda f:CACHE_T_SLOT
    sta f:CACHE_EV, x
own:
    ; Its own: the pose in the slot is the one `upload_npc_pose` compares.
    rep #$20
.a16
    lda f:CACHE_T_ROW
    tax
    sep #$20
.a8
    lda f:CACHE_T_POSE
    sta npc_buf + 12, x
    lda #1                      ; and if it animates standing still, its
    sta f:still_dirty           ; column goes up next frame: animated_stills.s
ready:
    rtl
.endproc

; Where row Y's own slot is, for `upload_npc_pose`: carry clear and
; `vq_dest` set, or carry set if it has none —it is out of view, and the pose
; it asked for waits in its row for `cache_want`—. Y as it came.
.proc cache_dest
.a8
.i16
    lda npc_buf + 8, y
    sta f:CACHE_T_EV
    jsr cache_event_x
    lda f:CACHE_EV, x
    cmp #$FF
    beq none
    jsr cache_a_to_x
    lda npc_buf + 8, y
    ora #$80
    cmp f:CACHE_KEY, x
    bne none                    ; someone else's by now
    jsr cache_tile
.a16
    asl a
    asl a
    asl a
    asl a
    ldx map_ofs
    clc
    adc f:map_table + M_VRAM_SPRITE, x
    sta vq_dest
    sep #$20
.a8
    clc
    rtl
none:
    sec
    rtl
.endproc

; A still row that a route turned, to pose A, from `refresh_npc`: Y the row.
; In a map with a cache it asks for the still pose that faces there instead
; of its own. Wally keeps still the ones that routes only turn —`turners`
; in its `moves`— and puts every pose of their characters among the
; cache's still poses, which are sorted: a character's twelve go together,
; so the new key is the old one moved by as much as the pose moves. The old
; pose is read from the key's entry, `(k * 12 + pose) * 3`, and not from
; +12, which a full queue leaves at $FF. Zounds' map 96:
; fifty-six floor switches that turn when pressed, two poses for all of
; them instead of a slot each.
;
; Elsewhere no still row is sent a route that turns it —it walks in a slot
; of its own—, and there is nothing to do. X is lost, as `refresh_npc`
; allows.
.proc still_turn
.a8
.i16
.ifdef posed_stills
    ; One drawn into the background only changes pose: its cell follows it
    ; in `posed_row`. See posed.s.
    pha
    lda npc_buf + 7, y
    and #$30
    cmp #$30
    bne an_object
    pla
    sta npc_buf + 12, y
    rtl
an_object:
    pla
.endif
.ifdef tiled_rows
    ; One drawn with a tile shows the same look in every pose, and its
    ; tile byte is that look: see tiled_rows.s.
    pha
    lda npc_buf + 7, y
    bpl a_character
    pla
    sta npc_buf + 12, y
    rtl
a_character:
    pla
.endif
    sta f:CACHE_T_POSE          ; the new pose
    lda f:SHARE_N
    bmi cache
    rtl
cache:
    rep #$20
.a16
    lda npc_buf + 6, y          ; its still pose's key
    and #$00FF
    asl a
    pha
    lda f:CACHE_REC
    tax
    lda f:cache_data + 1, x     ; where the map's still poses start
    clc
    adc 1, s
    tax
    pla
    lda f:cache_data, x         ; (k * 12 + pose) * 3
character:
    cmp #36
    bcc in_character
    sbc #36                     ; the carry is set
    bra character
in_character:
    sep #$20
.a8
    ldx #$0000                  ; the old pose, three at a time
thirds:
    cmp #3
    bcc counted
    sbc #3                      ; the carry is set
    inx
    bra thirds
counted:
    txa
    sta f:CACHE_T_KEY
    lda npc_buf + 6, y
    sec
    sbc f:CACHE_T_KEY
    clc
    adc f:CACHE_T_POSE
    jsl f:cache_was_note + FAST ; the look it had, while the new one goes up
    sta npc_buf + 6, y
    lda f:CACHE_T_POSE
    sta npc_buf + 12, y
    rtl
.endproc

; X: the event in `CACHE_T_EV`, to index `CACHE_EV`. Keeps A.
.proc cache_event_x
.a8
.i16
    pha
    rep #$20
.a16
    lda f:CACHE_T_EV
    and #$00FF
    tax
    sep #$20
.a8
    pla
    rts
.endproc

; X: A, a slot.
.proc cache_a_to_x
.a8
.i16
    rep #$20
.a16
    and #$00FF
    tax
    sep #$20
.a8
    rts
.endproc

; X: the cache's last slot, to walk them down to 0.
.proc cache_last
.a8
.i16
    rep #$20
.a16
    lda f:CACHE_N
    and #$00FF
    dec a
    tax
    sep #$20
.a8
    rts
.endproc

; Slot X's first tile in the sprite bank, in A, which comes back in sixteen
; bits.
.proc cache_tile
.a8
.i16
    rep #$20
.a16
    txa
    asl a
    clc
    adc f:CACHE_REC
    tax
    lda f:cache_data + 3, x
    rts
.endproc


; --- who waits ------------------------------------------------------------------
;
; When more rows are on screen than the cache has slots, the nearest to the
; hero get them, and the furthest wait. RM2k has no such limit: it draws
; everyone, and this is a divergence. Until 2026-12-08 the one that waited
; was whoever `build_oam` reached last, which has nothing to do with where
; anyone is —the table goes by layer and by Y—: on Vampires Dawn's Shannar,
; map 15, a door right in front of the hero went missing while villagers at
; the other end of the screen were drawn, and at its execution, on map 57,
; the townsfolk beside the guillotine went missing under the Mayor's box.
;
; **How far**: the cells the hero would walk to reach the row —the sum of
; both axes, from their pixels over sixteen—, and not the most of the two:
; the hero walks one axis at a time, so a row two cells away diagonally is
; four steps off, not two, and a door straight above at two is nearer.
; It also ties less often than the most of the two, which makes a ring of
; one distance out of a square. A tie goes to the lower event number. On a
; map that loops it is measured on the lap the row's pixels are on, not
; the one the screen shows: a row past the seam counts as far.
;
; **How it is chosen**, without sorting anyone: a pass of `build_oam` notes
; the nearest row that waited —`cache_waited`— and, in a pass that measures,
; how far each slot's nearest row is —`cache_held`—. At the end of the pass
; `cache_claim` compares them: if the furthest slot someone drew —of those
; only one row drew, if any; see below— is `CACHE_MARGIN` cells or more
; further than the one that waited, that slot
; is **reserved** for it through the next pass: whoever drew it waits there
; —`cache_drawn`—, nobody else can take it, since it was drawn in the last
; frame, and the one that waited takes it when it finds the cache full
; —`cache_reserved_mine`—, its pose going up in that vblank and the row
; drawn from the next frame, as any row that gets a slot. One slot changes
; hands per pass, the one that matters most; a crowd that comes into view
; settles over a frame per row that has to swap.
;
; **A slot several rows draw goes last**: a still pose that more than one
; row shows, or the slot of twins that animate together. Taking it from
; them for one nearer row would draw fewer characters for one: Vampires
; Dawn's execution, on map 57 with the hero by the scaffold, drew eleven
; rows from its nine slots, four of them the pit's fire on one slot, and
; nearest-first alone drew nine, the fire gone. So the furthest slot only
; one row drew goes first, and one several share only when every slot is
; shared.
;
; **Only after someone waited, and only when it can change**: a pass
; measures the slots only if the one before had someone waiting
; —`CACHE_MEASURE`—, so a map whose cache is not full pays for none of this
; but a comparison per pass; and of those, only the passes after one that
; reserved a slot, after the hero changes cell, and every eighth tick for
; the rows that walk. A crowd that stands still with the hero among it, as
; the execution's on map 57 does, is full on every pass, and measuring
; every row on every pass cost it a seventh of a frame's work.
;
; **Why a margin, and of two cells**: two rows at the same distance, or
; one apart, never swap, or a hero dithering between two cells would hand
; a slot back and forth on every step, and the one losing it misses the
; frame its pose takes to go up: a flicker. With two, a swap takes the
; hero or the rows walking two cells before the other one can swap back.
; A row whose slot was taken waits until it is again `CACHE_MARGIN` nearer
; than someone holding one.
;
; **And the first frame of a map**: `build_oam_settled` builds it again,
; with the screen off, after every pass that reserved a slot
; —`cache_settled`—, so the screen opens on who is nearest, up to
; `CACHE_MAX` swaps.
;
; Where a swap is lost, and asked for again at the end of the pass: a row
; that waits for the reserved slot but shows an old look in it
; —`cache_was_draw`—, or takes it for its new look —`cache_was_own`—,
; keeps it; those are not checked, to keep this bank's bytes.
;
; What it does not do: give the rows the running page names a slot first,
; a message's scene. Which events a page names is in its commands, and
; nothing at run time keeps a list of them; the speaker alone is cheap to
; know —`ev_running`— but at the scenes that need it the speaker is a
; director with no graphic, not one of the crowd.
CACHE_MARGIN = 2

.pushseg
.segment "FAR4"

; Nobody waited and nothing is reserved: from `cache_settle`. Keeps X and
; Y.
.proc cache_waits_forget
.a8
.i16
    lda #$FF
    sta f:CACHE_WANT_DIST
    sta f:CACHE_RES_SLOT
    sta f:CACHE_HERO_X          ; no cell: the first pass that waits measures
    sta f:CACHE_HERO_X + 1
    lda #0
    sta f:CACHE_MEASURE
    sta f:CACHE_SETTLE_N
    rtl
.endproc

; Row Y's distance from the hero, in cells along both axes, in A; $7E from
; 126 on, so that bit 7 of `CACHE_DIST` is free. Clobbers `temp`; keeps X
; and Y.
.proc cache_dist
.a8
.i16
    rep #$20
.a16
    lda npc_buf + 0, y
    sec
    sbc hero_x
    bpl across
    eor #$FFFF
    inc a
across:
    sta temp
    lda npc_buf + 2, y
    sec
    sbc hero_y
    bpl down
    eor #$FFFF
    inc a
down:
    clc
    adc temp
    lsr a
    lsr a
    lsr a
    lsr a                       ; sixteen pixels a cell
    cmp #$007E
    bcc near
    lda #$007E
near:
    sep #$20
.a8
    rts
.endproc


; Row Y is the one a slot was reserved for: carry clear, and that slot in A
; and `CACHE_T_SLOT`, for its pose to go up. Carry set if it is not, or if
; someone drew the slot in this pass after all. Keeps X and Y.
.proc cache_reserved_mine
.a8
.i16
    lda f:CACHE_RES_SLOT
    cmp #$FF
    beq not_mine
    lda npc_buf + 8, y
    cmp f:CACHE_RES_EV
    bne not_mine
    phx
    lda f:CACHE_RES_SLOT
    rep #$20
.a16
    and #$00FF
    tax
    sep #$20
.a8
    lda f:CACHE_AGE, x
    plx
    cmp #0                      ; `plx` set the flags from X: see AGENTS.md
    beq not_mine
    lda f:CACHE_RES_SLOT
    sta f:CACHE_T_SLOT
    clc
    rtl
not_mine:
    sec
    rtl
.endproc

; Row Y waits for a slot: in a pass that measures, it is the one to reserve
; one for if it is the nearest to the hero that waited, the lower event on
; a tie; in one that does not, only someone waited. Keeps X and Y.
.proc cache_waited
.a8
.i16
    lda f:CACHE_MEASURE
    bne measures
    lda #$FE                    ; a pass that does not measure claims
    sta f:CACHE_WANT_DIST       ; nothing: only that someone waited
    rtl
measures:
    jsr cache_dist
    cmp f:CACHE_WANT_DIST
    bcc nearer
    bne done
    lda npc_buf + 8, y          ; as near: the lower event
    cmp f:CACHE_WANT_EV
    bcs done
    lda f:CACHE_WANT_DIST
nearer:
    sta f:CACHE_WANT_DIST
    lda npc_buf + 8, y
    sta f:CACHE_WANT_EV
done:
    rtl
.endproc

; Row Y is about to be drawn from slot X: carry set if the slot is
; reserved for another row —see "who waits"—, and this one waits; else carry
; clear, and the slot measured as `cache_held` does. Keeps X and Y.
.proc cache_drawn
.a8
.i16
    txa
    cmp f:CACHE_RES_SLOT
    bne cache_held
    lda npc_buf + 8, y          ; its event
    cmp f:CACHE_RES_EV
    beq cache_held
    sec
    rtl
.endproc

; Row Y is drawn from slot X: in a pass that measures, the slot is as near
; as its nearest row, and with bit 7 set while only one row drew it —see
; "who waits": a slot several share goes last—. Carry clear; keeps X and Y.
; Right after `cache_drawn`, which falls into it.
.proc cache_held
.a8
.i16
    lda f:CACHE_MEASURE
    beq done
    lda f:CACHE_DIST, x
    cmp #$FF
    beq first
    and #$7F                    ; a second row: shared from now on
    sta f:CACHE_DIST, x
    jsr cache_dist
    cmp f:CACHE_DIST, x
    bcs done
    sta f:CACHE_DIST, x
done:
    clc
    rtl
first:
    jsr cache_dist
    ora #$80
    sta f:CACHE_DIST, x
    clc
    rtl
.endproc

; Slot X is row `CACHE_T_ROW`'s from now on, from `cache_took`: if it was
; reserved for it, it is no longer —others showing the same pose may draw
; it—, and it is as near as the row. Keeps X; Y is lost.
.proc cache_handed
.a8
.i16
    txa
    cmp f:CACHE_RES_SLOT
    bne measured
    lda #$FF
    sta f:CACHE_RES_SLOT
measured:
    rep #$20
.a16
    lda f:CACHE_T_ROW
    tay
    sep #$20
.a8
    jmp cache_held
.endproc

; The end of a pass of `build_oam` in a map with a cache: the reservation of
; the last one is over, and if a row waited and a slot's row is
; `CACHE_MARGIN` cells further from the hero, that slot is reserved for it
; through the next. And whether the next pass measures. See "who waits".
.proc cache_claim
.a8
.i16
    lda #$FF
    sta f:CACHE_RES_SLOT
    lda f:CACHE_WANT_DIST
    cmp #$FF
    beq measure                 ; nobody waited
    lda f:CACHE_MEASURE
    beq measure                 ; the slots were not measured in this pass
    stz temp                    ; the furthest so far
    rep #$20
.a16
    lda f:CACHE_N
    and #$00FF
    dec a
    tax
    sep #$20
.a8
further:
    lda f:CACHE_DIST, x
    cmp #$FF
    beq nearer                  ; nobody drew it: free soon, for anyone
    cmp temp
    bcc nearer
    sta temp
    txa
    sta temp + 1
nearer:
    dex
    bpl further
    lda temp
    and #$7F                    ; shared or not
    sec
    sbc f:CACHE_WANT_DIST
    bcc measure                 ; every slot's row is nearer
    cmp #CACHE_MARGIN
    bcc measure
    lda temp + 1
    sta f:CACHE_RES_SLOT
    lda f:CACHE_WANT_EV
    sta f:CACHE_RES_EV
measure:
    ; Whether the next pass measures: only if someone waited in this one,
    ; and then if this one reserved a slot —a crowd still settling—, if the
    ; hero is on another cell than when the slots were last measured, or on
    ; every eighth tick, for the others that walk. See "who waits".
    lda f:CACHE_WANT_DIST
    cmp #$FF
    beq unmeasured              ; nobody waited
    lda #$FF
    sta f:CACHE_WANT_DIST
    lda f:CACHE_RES_SLOT
    cmp #$FF
    bne measured
    rep #$20
.a16
    lda hero_x
    and #$FFF0
    cmp f:CACHE_HERO_X
    bne moved
    lda hero_y
    and #$FFF0
    cmp f:CACHE_HERO_Y
    bne moved
    sep #$20
.a8
    lda ticks
    and #7
    beq measured
unmeasured:
    lda #0
    sta f:CACHE_MEASURE
    rtl
.a16
moved:
    sep #$20
.a8
measured:
    lda #1
    sta f:CACHE_MEASURE
    rep #$20
.a16
    lda hero_x
    and #$FFF0
    sta f:CACHE_HERO_X
    lda hero_y
    and #$FFF0
    sta f:CACHE_HERO_Y
    lda f:CACHE_N
    and #$00FF
    dec a
    tax
    sep #$20
.a8
    lda #$FF
forget:
    sta f:CACHE_DIST, x
    dex
    bpl forget
    rtl
.endproc

; From `build_oam_settled`, after a pass: carry set if it reserved a slot,
; so that another pass hands it over before the screen opens; up to
; `CACHE_MAX` of them, so that it ends whatever the rows do.
.proc cache_settled
.a8
.i16
    lda f:CACHE_RES_SLOT
    cmp #$FF
    bne more
    ; Or if someone waited —it goes on measuring— with a slot nobody drew in
    ; the pass, which it can take in the next: only after `cache_kept`.
    lda f:CACHE_MEASURE
    beq none
    rep #$20
.a16
    lda f:CACHE_N
    and #$00FF
    tax
    sep #$20
.a8
    bra test
each:
    lda f:CACHE_AGE, x
    bne more
test:
    dex
    bpl each
    bra none
more:
    lda f:CACHE_SETTLE_N
    inc a
    sta f:CACHE_SETTLE_N
    cmp #CACHE_MAX + 1
    bcs none
    sec
    rtl
none:
    clc
    rtl
.endproc
.popseg

.assert CACHE_EV + EV_MAX <= CACHE_N + $80 + EV_MAX, error, "the cache's events overflow its RAM"

