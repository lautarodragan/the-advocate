.segment "CODE"

; --- dumping the map to VRAM ------------------------------------------------
; All by DMA and with the screen off, which is when VRAM can be written
; without fighting the PPU.
; Loads in full the map whose index comes in A **as sixteen bits**: its data
; to VRAM and to CGRAM,
; its tables to where the ROM looks for them, the camera where the hero
; starts and the tilemap window filled. It is everything that has to be done
; to change map.
;
; This cannot be called with the screen on: it writes VRAM and CGRAM by DMA,
; which the PPU does not allow outside vblank.
.proc enter_map_no_events
.a16
.i16
    ; A page that goes on after the jump keeps its bytecode, which is about
    ; to be overwritten: see `code_carry_before`. With `map_current` still
    ; the one being left.
    pha
    sep #$20
.a8
    jsl f:code_carry_before + FAST
    rep #$20
.a16
    pla
    sta map_current             ; to know whether the next jump changes map
    sep #$20
.a8
    jsr turn_clear              ; the rows are going to be different
    jsr battle_anim_clear       ; and the battle animation does not carry on
.if ::DEBUG_SCREEN
    jsl f:dbg_counts_zero + FAST ; the PPU's counts are this map's: see debug_switches.s
.endif
    rep #$20
.a16
    stz sub_n                   ; and the tile substitutions are lost when
    stz sub_refresh             ; loading a map, as in RM2k: see `sub_n`
    sep #$20
.a8
    jsl f:pic_clear + FAST      ; and the pictures are erased: it is the
                                ; `erase_on_map_change` of Game_Pictures, and
                                ; besides, their tiles belong to the map
    stz counter_visible         ; and the counter, which in RM2k is pictures
    jsl f:package_load_l        ; the map's audio, during the fade
    rep #$20
.a16
    lda map_current
    asl a
    asl a
    asl a
    asl a
    asl a
    asl a
    asl a                       ; times MAP_STRIDE, which is 128
    sta map_ofs
    tax

    ; The battle animation's layout on this map: which tile its box falls on
    ; and with which palette, or that it is not drawn here. It needs
    ; `map_current` and `map_ofs`, which have just been set.
    phx
    sep #$20
.a8
    jsl f:anim_drawing_map      ; enters and leaves with the accumulator at eight
    jsl f:encounter_map         ; and every how many steps there is an encounter here
    rep #$20
.a16
    plx

    ; What is looked at often is copied; what is used once is read in place.
    lda f:map_table + M_MAP_BW, x
    sta map_width
    asl a
    sta map_cw                  ; the width in 8x8 cells is double
    lda f:map_table + M_MAP_BH, x
    sta map_height
    asl a
    sta map_ch
    ; And how many bytes each cell of its grid takes: see `GRID`. The flag
    ; is a byte, so the one after it —the next pointer's— is masked out.
    lda f:map_table + M_GRID_NARROW, x
.ifdef rom_grids
    jsl f:grid_find             ; and whether it stays in the cartridge, bit 1: rom_grid.s
    and #$0001
.else
    and #$00FF
.endif
    bne narrow_grid
    lda #2
    sta cell_bytes
    lda #$FFFF
    bra grid_width_set
narrow_grid:
    lda #1
    sta cell_bytes
    lda #$00FF
grid_width_set:
    sta cell_mask
    lda f:map_table + M_CAM_MAX_X, x
    sta cam_max_x
    lda f:map_table + M_CAM_MAX_Y, x
    sta cam_max_y
    lda f:map_table + M_EV_COUNT, x
    ; Everything that sweeps events goes up to here and not up to `EV_MAX`:
    ; with the hundred and twenty, a map with four events swept a hundred and
    ; sixteen too many and that was enough to lose the frame.
    sta ev_total
    jsr note_twins
    lda f:map_table + M_NPC_COUNT, x
    asl a
    asl a
    asl a
    asl a                       ; times sixteen: NPC_STRIDE
.assert NPC_STRIDE = 16, error, "the computation above multiplies by sixteen by hand"
    sta npc_total

    ; The pointers to the poses, in ROM, and to the block table and its
    ; passability, which live in WRAM behind the grid —`lz2_grid` puts them
    ; there, below—. The second block pointer points eight bytes further,
    ; which is where each block stores its upper layer; adding eight cannot
    ; overflow the bank because the converter keeps the whole table inside
    ; $7F's half: see `check_map` in `rm2k-snes-mapdata`.
    lda f:map_table + M_PTR_NPC_POSES, x
    sta poses_ptr
    lda f:map_table + M_PTR_MAP_BLOCKS, x
    sta blocks_ptr
    clc
    adc #8
    sta blocks8_ptr
    lda f:map_table + M_PTR_BLOCK_PASS, x
    sta pass_ptr
    sep #$20
.a8
    lda f:map_table + M_PTR_MAP_BLOCKS + 2, x
    sta blocks_ptr + 2
    sta blocks8_ptr + 2
    lda f:map_table + M_PTR_BLOCK_PASS + 2, x
    sta pass_ptr + 2
    lda f:map_table + M_PTR_NPC_POSES + 2, x
    sta poses_ptr + 2

    ; Where the hero starts: wherever the record says, unless the caller left
    ; an entry set, which is what a door does. The camera is placed before
    ; filling the window, because the window is filled around it.
    rep #$20
.a16
    lda entry_x
    cmp #$FFFF
    bne from_door
    lda f:map_table + M_HERO_START_X, x
    sta hero_x
    lsr a
    lsr a
    lsr a
    lsr a
    sta tile_x
    lda f:map_table + M_HERO_START_Y, x
    sta hero_y
    lsr a
    lsr a
    lsr a
    lsr a
    sta tile_y
    bra set

from_door:
    sta tile_x
    asl a
    asl a
    asl a
    asl a                       ; the cell is 16 pixels
    sta hero_x
    lda entry_y
    sta tile_y
    asl a
    asl a
    asl a
    asl a
    sta hero_y
    lda #$FFFF
    sta entry_x                 ; consumed: the next load goes back to the record

set:
    sep #$20
.a8
    ; And standing on it: a step halfway along is cut short, as
    ; `Game_Character::MoveTo` sets the remaining step to zero. A teleport
    ; from a page comes whenever the page gets there, and the hero may be
    ; mid-step of a route a parallel page gave him: Zounds' maps 26 and 27
    ; walk him on both, and he landed on 27 with half of 26's diagonal
    ; step still to go, which the camera followed down and right after the
    ; fade-in. The route itself is not cancelled: `MoveTo` does not.
    stz step_left
    stz moving
    lda f:map_table + M_BG12NBA_VALUE, x
    sta BG12NBA
    ; And the background's tilemap, which also comes from the layout: almost
    ; always at $5800, but not in all of them. It is copied to RAM because
    ; `build_column` and `build_row` add it, and they have X busy and cannot
    ; read the table.
    rep #$20
.a16
    lda f:map_table + M_VRAM_MAP, x
    sta f:FAR_VRAM_MAP
    sep #$20
.a8
    xba
    ora #MAP_LAYOUT
    sta BG1SC

    ; The panned camera goes back to zero when changing map, and at once: it is
    ; what `Game_Player::PerformTeleport` does with `map_changed`, which gives
    ; `pan_current` and `pan_finish` back their default value. A jump to the
    ; same map does not go through here and does not touch it, which is also
    ; what RM2k does.
    rep #$20
.a16
    stz pan_x
    stz pan_y
    stz pan_dest_x
    stz pan_dest_y
    stz pan_px
    stz pan_py
    sep #$20
.a8
    jsr pan_recentre            ; and the camera on the hero, locked or not

    ; Whether the map shows its panorama, before loading anything: the
    ; loads ask. See pano.s.
    jsl f:pano_find
.ifdef paint_table
    jsl f:paint_find            ; and whether it is painted: see painted.s
.endif
.ifdef wrap_maps
    jsl f:wrap_find             ; and whether it loops: see wrap.s
.endif
.ifdef posed_stills
    jsl f:posed_find            ; and its events drawn into the background: posed.s
.endif
.ifdef posed_groups
    jsl f:group_find            ; and its groups of them: posed.s
.endif
    ; The grid, to WRAM, before anyone asks about a cell: it comes compressed.
    ; See `GRID`.
    jsl f:lz2_grid + FAST
    jsr follow_camera
    jsr load_map
    jsr load_above
    jsr load_sprite
    jsr load_npcs
    jsr load_route_graphics
    jsr load_ev_pos             ; and where each event starts, with or without a graphic
    stz refresh
    stz common_none             ; see common_events.s, as the other two
    rep #$20
.a16
    lda #0
    sta f:vr_n                  ; and the variables noted for it: see `var_settle`
    sep #$20
.a8
    ; Before the refresh, not after: the previous map's marks are worth
    ; nothing here —their event indices would point at other events— and the
    ; refresh is the one that turns `FLAG_AUTO` back on for the ones it
    ; applies to.
    jsr clear_waits
    jsr clear_parallel
    jsl f:applied_forget        ; every row is set up again
    jsr page_routes             ; and the move routes of the active pages themselves
.ifdef posed_groups
    jsl f:group_enter           ; and the groups whose leader has a page, into
.endif                          ; the grid before the window: posed.s
    ; The actor table belongs to this map, so where the leader's poses fall
    ; changes when changing map even if the party is the same.
    jsr pick_hero_graphic
    jsr window_start            ; leaves strip_step_col ready, which the hero's pointer uses
    ; What fills the window is left for the fade's black ticks when there is
    ; one: see `tail_pump`.
    lda f:LOAD_DEFER
    bne window_later
    jsr clear_tilemaps          ; what `fill_columns` does not overwrite, from the map before
    jsr fill_columns
window_later:
    jsr load_window             ; tiles, palette, its own tilemap and HDMA tables
    jsr init_hero_ptr

    ; The tint is game state, not map state: it survives the teleport. The
    ; palettes just uploaded are the cartridge's, untinted, so they are tinted
    ; again here. With a neutral tint the computation is i*100/100 and leaves
    ; the colors where they were, so there is no need to ask whether there is
    ; a tint: the path is always the same.
    stz flash_ready             ; whatever was in `pal_buf` no longer
                                ; belongs to this map; the next frame
                                ; builds it again if the flash goes on
    stz tint_pending            ; and a tint held through the fade —see
    stz tint_half               ; `event_tint`— is this one: done once
    lda f:LOAD_DEFER
    bne tint_later              ; and it too, inside a fade: see `tail_pump`
    jsr apply_tint
    jsr upload_tint             ; the screen is off: it goes now
tint_later:
    ; And the carried bytecode, now that nothing else uses `LZ2_BUFFER`.
    jsl f:code_carry_after + FAST
    ; And the mode, if this map's panorama or the previous one's asks to
    ; change it.
    jsl f:pano_ppu
    rts
.endproc

; And this is what has to be called: it loads the map and runs its automatic
; events.
;
; If an event requests a teleport, the cycle repeats here and not inside the
; interpreter. Calling enter_map from the interpreter would be recursion,
; and two maps that point at each other would make it infinite: the stack
; sinks to the bottom and the console does anything at all. The cap on
; iterations is there for the same reason, for the case where they point at
; each other through a longer cycle.
.proc enter_map
.a16
.i16
    pha                         ; the map index, which what follows would clobber
    sep #$20
.a8
    lda #JUMPS_MAX
    sta jumps_left              ; with stx it would be two bytes and clobber the next one
    rep #$20
.a16
    pla
    jsr enter_map_no_events
    rts
.endproc

; Restores what the slot screen overwrote on the map, and nothing else. It is
; for the save point, which opens it with the game running; the title does
; not need it because on leaving it loads the whole map.
;
; What it overwrote, in VRAM words: the tiles at SLOT_VRAM and the tilemap
; at SLOT_MAP, which are chosen to fall inside BG1's tile bank **in every
; layout** of `vram_layout` —the converter checks it—. The sprites, the upper
; layer, the window and the map's two tilemaps are left outside. It was not
; so with the title menu's addresses: in the wide layout the sprites start at
; $4000 and the tilemap at $4400 landed on them, which showed as 267 pixels on
; the hero of map 73 with party 11 —block 0's was spared—. And in CGRAM,
; palette 0: the background color and the message window, plus the map's
; first colors. The registers: BG2SC, BG12NBA, TM and BG2's scroll.
;
; So the tile bank is uploaded again with `load_map` —which also brings the
; lower CGRAM and the map's, and the drawing of the animation that applies—,
; it is tinted again because what was uploaded comes untinted, and the
; registers are set by `ppu_init` plus the map's BG12NBA and BG1SC. It is a
; subset of `enter_map_no_events`, chosen by hand: what is missing from
; there is state —events, routes, poses, the VRAM queue— and restoring it
; would restart the game.
;
; The screen is turned off by hand and **is not turned back on here**:
; `flush_video` writes `brightness` in the next vblank, and so the map appears on
; a whole frame and not halfway through one. We get here just after a vblank
; starts —the slot screen leaves right after its `read_pad`—, so the
; turn-off also lands on a frame boundary. Measured: **two** black frames
; show and then the map, because `load_map`'s 30 KB do not fit in one vblank
; and that tick lasts two frames —`lost_frames` counts one—. In RM2k
; closing the scene takes a transition, so it does not look out of place.
.proc back_to_map
.a8
.i16
    lda #$80
    sta INIDISP
    jsr ppu_init
    ldx map_ofs
    lda f:map_table + M_BG12NBA_VALUE, x
    sta BG12NBA
    lda f:map_table + M_VRAM_MAP + 1, x
    ora #MAP_LAYOUT
    sta BG1SC                   ; the battle leaves it pointing at its scene
    jsr load_map
    ; And the upper layer, because of its palette: the screen's faces use up
    ; to eight BG2 palettes, that is entries 16 to 127, and `load_map`
    ; restores only the background's. The upper ones start at ABOVE_FIRST,
    ; which can fall in there.
    jsr load_above
    jsr apply_tint
    stz flash_ready             ; `pal_buf` was from before; if the flash goes on,
                                ; the next frame builds it again
    jsr upload_tint
    ; `load_map` and `load_above` decompress into `LZ2_BUFFER`, and so does
    ; the battle —it is `SCN_CLEAN`—: the battle animation's last frame was
    ; there, and its tiles can no longer be erased one by one. Its box starts
    ; clean, and the next frame is built over it. See `anim_buf_clear`.
    jsl f:anim_buf_clear
    ; And for the same reason the bytecode of a page that goes on from
    ; another map: see `code_carry_after`.
    jsl f:code_carry_after + FAST
.ifdef SHADOW_PICTURES
    jsl f:shadow_lost           ; its tables were in what the battle took
.endif
    jsl f:big_again + FAST      ; and over the map, the big picture that was up
    rts
.endproc

; And coming back from a **battle**, which overwrites much more than the slot
; screen.
;
; `back_to_map` is enough for the shop, the menu and the slots because all
; three write nothing but `SLOT_VRAM` and `SLOT_MAP`, chosen to fall
; inside BG1's tile bank in every layout. The battle scene is not:
; `scene_upload` uploads **32 KB**, that is words $4000 to $8000, plus its
; tilemap at $3800 and 64 bytes at word 0. In the layouts of `vram_layout`
; that takes out, besides BG1's bank:
;
;   $5800  the map's tilemap            `fill_window` fills it; in the layout
;                                       that moves it down to $1800 it is not
;                                       touched, and `fill_window` refills it
;                                       all the same
;   $7800  the upper layer's            the same
;   $6800  the window's tiles           `load_window`, with its tilemap and HDMA
;   the sprites                         `load_sprite`: they start at 0, and
;                                       word 0 takes out the hero's first two
;                                       tiles
;
; None of that is restored by `load_map`, so until 2026-09-13 the map came
; back from battle with the background turned to garbage. What does **not**
; go here is `load_npcs` or `load_route_graphics`: they copy tables from the
; cartridge to RAM, the battle does not touch them, and restoring them would
; erase whatever the events had moved before the battle.
;
; It goes apart from `back_to_map` and not inside it so as not to charge
; the shop, the menu and the slots for the 64 columns of `fill_window`, which
; are the only moment when that much tilemap is written at once: they do not
; need it, and one more lost frame would be eaten by the suite cases that
; look at them.
.proc back_from_battle
.a8
.i16
    lda #$80
    sta INIDISP                 ; what follows writes VRAM by DMA
    jsl f:scene_cgram_restore   ; the palettes the battlers took
    jsr npc_poses_forget        ; before: see `cache_load`
    jsr load_sprite             ; the pose bank, the object palette and OBSEL
    jsr load_window
    ; The grid, which the battle overwrote: its half of bank $7E holds the
    ; troop's battlers —`SCN_BATTLERS`—, and in the middle of bank $7F is
    ; `SCN_SCENE`, over the rest of the grid and what lives behind it. It is
    ; decompressed again in full, as when entering the map. Before
    ; `fill_window`, which reads it.
    jsl f:lz2_grid + FAST
.ifdef posed_stills
    jsl f:posed_sync            ; with the cells its events showed: posed.s
.endif
.ifdef posed_groups
    jsl f:group_sync            ; and the groups that showed: posed.s
.endif
    jsr fill_window
    jmp back_to_map
.endproc

; Starts a teleport fade. A carries what has to be done when the screen
; reaches black; the map, if needed, is already in `fade_map`.
.proc start_fade
.a8
.i16
    sta fade_kind
    lda #1
    sta fade
    ; The fade's clock is **loop iterations**, that is ticks, and not hardware
    ; frames: that way the fade lasts FADE_TOTAL ticks however long the
    ; map load inside the black takes.
    ;
    ; It was counting `boot_frames` —hardware frames— since the load started
    ; taking six or seven frames inside a single iteration: counting
    ; iterations the fade lasted that much longer **in frames**, and the
    ; harness, which counted frames, ended up offset. Since 2026-09-08 the
    ; harness counts ticks —see `ticks`— so the clock is the same on both
    ; sides again and the one that absorbs the delay is the wall clock.
    ;
    ; The start is set by `fade_from`, in bank 1, because with the cut it
    ; is not `ticks`: see `teleport_transition.s`.
    jsl f:fade_from
    ; And **this** tick is already the fade's first: it darkens, and the
    ; animations do not count it. It is what the RPG_RT does, measured on
    ; 2026-09-29 with the map 16 cutscene: the first darker frame is 90 after
    ; the `Wait 15` that comes before the `Teleport` —the teleport's own
    ; frame— and the ChipSet's water stays still from that one to the last
    ; one of the fade, both included. Here it went dark one tick later, with
    ; the jump's tick still lit, and the round lasted a tick more than the
    ; original. Only the brightness is written: the load, if this tick is
    ; already past `FADE_LOAD` —the cut's is—, waits for the next one's
    ; `fade_tick`, at the top of the loop, and not here in the middle of it.
    lda ticks
    sec
    sbc fade_base
    jsr fade_brightness
    rep #$20
.a16
    lda f:frozen_ticks
    inc a
    sta f:frozen_ticks
    sep #$20
.a8
    rts
.endproc

; One frame of the fade. Returns A nonzero while the game has to stay still,
; which is the whole time it lasts.
;
; RM2k freezes the whole scene while the transition runs: `Scene::MainFunction`
; sees `IsAsyncPending()` and calls `Player::Update(false)`, which updates
; nothing. Here it is the same by default: the main loop skips the
; interpreter, the hero, the events, the timer and everything that moves
; anything. What keeps running is the music, which in RM2k does not stop
; either; and the map's events run once in the black, right after the load:
; see `black_pass`.
.proc fade_tick
.a8
.i16
    lda fade
    beq none
    lda ticks                   ; the low byte is enough: the fade lasts 68
    sec
    sbc fade_base
    cmp #FADE_TOTAL
    bcs finish
    cmp #FADE_LOAD
    bcc ramp                    ; still going dark
    pha
    jsr load_requested          ; only once: it turns itself off
    ; The cut for showing has no way back up: the fade ends on the load's
    ; tick, which stays frozen, and the next vblank already writes full
    ; brightness. And with the screen erased by an event it ends there too,
    ; but black: an `EraseScreen` is only the way down, and a teleport with
    ; the screen erased does not show it. See `teleport_transition.s`.
    jsl f:fade_after_load       ; carry: it ends here, with A the brightness
    bcs cut_in
    pla
ramp:
    ; And what the load left for later —the window and the tint, `tail_pump`,
    ; and the package's uploads, `upload_placed`—, in what is left of the
    ; frame: the frozen ticks are idle.
    jsl f:package_pump_l        ; keeps A
    jsr fade_brightness
    lda #1                      ; the game stays frozen
    rts
cut_in:
    jsl f:package_finish_l      ; the fade ends: no music may be left waiting
    sta brightness
    pla
    stz fade
    lda #1                      ; this tick, the load's, stays frozen
    rts
finish:
    jsl f:package_finish_l      ; the fade ends: no music may be left waiting
    stz fade
    lda #BRIGHTNESS_MAX
    sta brightness
none:
    ; And without a fade, an inn may be waiting for its music, with the world
    ; frozen the same way: `inn_tick` answers in A and Z as this does.
    jsl f:inn_tick
    rts
.endproc

; The brightness on tick A of the fade, counted from the teleport's own tick,
; which is 0 and already one step darker. Going down, the ramp is read
; backwards and starts at its second to last step —the last one is full
; brightness, which is what the tick before showed—; then the black in the
; middle; and going up the ramp ends on the fade's last tick, FADE_TOTAL - 1.
.proc fade_brightness
.a8
.i16
    cmp #(FADE_RAMP - 1)
    bcs down_done
    eor #$FF
    clc
    adc #(FADE_RAMP - 1)        ; FADE_RAMP - 2 - t
    bra in_ramp
down_done:
    sec
    sbc #(FADE_TOTAL - FADE_RAMP)
    bcs in_ramp                 ; past the load: the ramp back up
    stz brightness              ; the black in the middle
    rts
in_ramp:
    rep #$20
.a16
    and #$00FF
    tax
    sep #$20
.a8
    lda fade_ramp, x
    sta brightness
    rts
.endproc

; The song the map being entered turns on, between `map_song_mute` and the
; end of the load, or $FF if nothing has to be turned on. In far RAM because
; bank 0's BSS is full.
.pushseg
.segment "FARBSS"
MAP_SONG: .res 1
.popseg

; 1 while a teleport's fade loads the map: what of the load nobody needs
; before the fade ends is left for its frozen ticks, which are idle CPU
; —the window and the tint, see `tail_pump`, and the package's uploads, see
; `upload_placed`—. Set by `map_access_enter`,
; which only a map load calls, from `fade`; back to 0 when the fade ends,
; in `package_finish_l`. A load outside a fade —the boot, a new game, a
; save from the title— does everything at once, as always.
.pushseg
.segment "FARBSS"
LOAD_DEFER: .res 1
.popseg

; --- the load's frames, counted as the fade's black ticks -------------------
;
; The load runs in a single tick of the fade, `FADE_LOAD`, and that tick
; lasts as many frames as the load takes, most of it decompressing the grid
; and the tiles. The fade's black that follows is RM2k's number of ticks,
; RM2k's, and a tick is a loop iteration: so every frame of the load was
; black **added** to RM2k's. Now, while the load decompresses, each vblank
; that goes by is one of those black ticks: `ticks` and `frozen_ticks` go
; up as a frozen iteration's would, and the fade, which counts ticks, has
; that many fewer black ticks left after the load. A door between
; neighbours goes back to RM2k's black; a load longer than the black still
; stretches it, by what does not fit.
;
; It is what a decompressor that stops at the end of a tick and goes on in
; the next would give, without stopping it: a black frozen tick does
; nothing the load needs —the screen is already black and in forced
; blanking, the world does not run, and the package's uploads and the
; tail, `tail_pump`, wait for the load to end anyway—, so the load does not
; have to give the loop its turn. What those counted ticks skip is
; `flush_video` —nothing to show: the screen is black—, the pad, which a
; frozen tick does not read, and `anim_tick`, whose clock a frozen tick
; does not move. Both counters go up together and between two commands of
; the decompressor, so nothing reads one moved without the other: the
; animations' clock, `ticks` minus `frozen_ticks`, stays where it was.
;
; Only between the decompressor's commands —`LZ2_BODY` with `polls`, and
; `LZ2_BODY_MSU`'s for the streams in the `.msu`— and between the blocks of
; the samples of the song the map turns on —`load_poll_if`—, which is most
; of a load; and only when the fade goes on black after the load:
; not with the cut, nor with the screen erased by an event, which end the
; fade on the load's tick and have no black ticks to give. **It leaves the
; last black tick to the loop**, which on it does whatever the tail and the
; package still have waiting: see `package_settle`.
;
; **One tick per frame, as the harness counts them**: the harness reads
; `ticks` once a frame and counts a tick when it moved, so two in one frame
; would be one tick for it and the clocks of the two sides would part. A
; tick counted here goes in the frame's first command, and the loop's own,
; at the end of the load's iteration, would land in the same frame as the
; last one counted: so the load's end waits for the next vblank if a tick
; was counted in this frame —`load_poll_end`—, at most one frame.
.pushseg
.segment "FARBSS"
LOAD_POLL:       .res 1         ; 1 while the load's decompressions poll
LOAD_FRAME:      .res 1         ; `boot_frames` the last time they did
LOAD_COUNTS:     .res 1         ; how many black ticks the load counted
LOAD_COUNTED_AT: .res 1         ; and `boot_frames` when it counted the last
.popseg

; What the map being entered does to the music, which is easyrpg's
; `Game_Map::PlayBgm`: its song, if it has one —`map_song`, which already
; resolved the tree's inheritance—. Returns with A holding the song to turn on
; when the map is loaded, or $FF if nothing has to be touched, and in that
; case whatever was playing goes on.
;
; Nothing is touched in two cases:
;
; * `map_song` at $FF: the map has no song, or it is `music_type` 1, "an
;   event decides". Also a song beyond `SONG_TOTAL`, same as `op_bgm` does.
; * **the song is the one already playing**. `Game_System::BgmPlay` with the
;   same name does not restart it: going from one Rat Tracks map to the other
;   does not send `KSSMKEND` back to the start. With one exception, which is
;   theirs too: if it was fading out because of a `FadeOutBGM` —their
;   `music_stopping`— it does start from zero.
;
; The second is `song_playing`, which is also what a `PlayBGM` asks, and
; then only its level changes, to the new map's: see `bgm_level_map_on`.
;
; If it has to change, it is silenced here, with the screen already black: the
; MSU-1 stops and the SPC700 releases the voices, as in `battle_bgm`.
.proc map_song_mute
.a8
.i16
    ldx fade_map
    lda f:map_song, x
    cmp #SONG_TOTAL
    bcs nothing                 ; $FF, or one the cartridge does not carry
.ifdef SONGS_STARTING_OVER
    jsl f:map_song_playing      ; by its level too: another side starts it over
.else
    jsl f:song_playing
.endif
    bcs goes_on
    pha
    lda #$FF
    jsr battle_bgm              ; silence: the track stops, the voices release
    pla
    rts
goes_on:
    jsl f:bgm_level_map_on      ; X is still `fade_map`
nothing:
    lda #$FF
    rts
.endproc

; What map X —the cartridge's index, sixteen bits— allows, over the
; permissions: `Game_Map::Setup` writes the save, escape and teleport ones
; each time a map is entered, so a `ChangeSaveAccess` lasts until the next
; map, and a map that allows saving gives back what a page had forbidden.
; The tree's "the parent's" were resolved by the converter: `map_access`
; carries per map the bits it forbids. Only on a change of map and on a new
; game —`Setup`—: not on a jump to the same map, which RM2k does not set up
; again, nor on loading a save, whose permissions are the ones it carries
; (`SetupFromSave`). Keeps A.
;
; And the menu's request, `ACCESS_REQUESTED`, dies here: `Game_Player::MoveTo`
; ends with `SetMenuCalling(false)`. The B a parallel page takes to leave
; notes it too, and until 2026-12-23 it crossed the fade: LISA: The First's
; inventory is a map one leaves so, and the pause menu opened behind it.
; `move_hero_to` does the same for a jump inside the map.
;
; And the pure parallel common events are owed a run, as with the
; permission opcode: the one that forbids saving every frame while a switch
; is off —ABL's `DisableSaving`— takes it back down on the next frame, which
; is what RM2k's every frame gives.
.pushseg
.segment "FAR2"
.proc map_access_enter
.a8
.i16
    pha
    jsl f:load_defer            ; a load inside a fade defers: see `LOAD_DEFER`
    lda f:FAR_LENGTH + FAR_ACCESS
    and #<~(ACCESS_MAP | ACCESS_REQUESTED)
    ora f:map_access, x
    sta f:FAR_LENGTH + FAR_ACCESS
    lda #1
    sta f:compar_owed
    pla
    rtl
.endproc

.popseg

.pushseg
.segment "FAR4"
; At boot, before anything is decompressed: far RAM starts with garbage on
; the console —bsnes does it too, snes9x does not—, and `lz2_decompress`
; reads `LOAD_POLL` on every stream, a load's or not, and `code_carry_after`
; reads `TAIL_PENDING` on every load. And `KEEP_ON`, which every route a
; refresh loads asks: see `route_keep_apply` in event_pages.s. A8.
.proc load_clear
.a8
    lda #0
    sta f:LOAD_POLL
    sta f:LOAD_COUNTS
    sta f:BLACK_PASS            ; which the interpreter asks: see `black_pass`
    sta f:SONG_HELD
    sta f:TAIL_LEN
    sta f:TAIL_PENDING
    sta f:KEEP_ON
    rtl
.endproc

; The fade's state for the load about to start, from `map_access_enter`:
; whether it defers —`LOAD_DEFER`—, the tail from its first step, and
; whether its frames are counted as black ticks —`LOAD_POLL`—. Keeps X.
.proc load_defer
.a8
.i16
    lda #0
    sta f:LOAD_TAIL             ; and the tail starts from its first step
    sta f:LOAD_POLL
    sta f:LOAD_COUNTS
    lda f:fade
    sta f:LOAD_DEFER
    beq out
    jsl f:fade_after_load + FAST ; carry: the fade ends on the load's tick,
    bcs out                     ; with no black after it
    lda f:boot_frames
    sta f:LOAD_FRAME            ; the load's own frame is the loop's tick
    lda #1
    sta f:LOAD_POLL
out:
    rtl
.endproc

; `load_poll`, which counts them, lives in decompress.s, beside the bodies
; that call it: see there why.

; `load_poll` from a loop of the load that is not the decompressor's —the
; song's samples, which `song_ensure` uploads whole, a block at a time—:
; only while the load polls and a vblank went by. Keeps X and Y; clobbers A.
.proc load_poll_if
.a8
    lda f:LOAD_POLL
    beq out
    lda f:boot_frames
    cmp f:LOAD_FRAME
    beq out
    jsl f:load_poll
out:
    rtl
.endproc

; The load ended: no more polling, and if a tick was counted in this
; frame, the loop's own waits for the next one. From `package_pump_l` and
; `package_finish_l`, the first thing after the load. A8, I16; keeps X and
; Y.
.proc load_poll_end
.a8
.i16
    lda #0
    sta f:LOAD_POLL
    lda f:LOAD_COUNTS
    beq out
    lda #0
    sta f:LOAD_COUNTS
    lda f:LOAD_COUNTED_AT
wait:
    cmp f:boot_frames
    beq wait                    ; the NMI moves it: see `nmi_boot`
out:
    rtl
.endproc

; --- the pass in the black ---------------------------------------------------
;
; **Every way into a map runs `UpdateMapEvents` once before the map shows**:
; easyrpg's `Scene_Map::PreUpdate`, which is `Game_Map::Update` with
; `is_preupdate` —the owed refresh, the common events, the map's events with
; their parallel pages, their steps and the autostart marks, and it returns
; before the hero, the message, the timer, the screen's effects and the
; foreground—. So what a parallel page does on its first run —a song over
; the map's, a tint, a picture, a tile— is there when the map first shows.
; Until 2026-12-16 it ran on the first tick after the fade: Vampires Dawn's
; map 172 played its own song for 37 frames before its event's.
;
; It runs after a teleport's load, a jump inside the same map —
; `FinishPendingTeleport2` does not ask whether the map changed—, a new game
; and a loaded save —`Start2`—; **not** on the way back from a battle, a
; shop or a menu, whose `Continue` does not call it. After the map's song
; is asked for, as `PerformTeleport` and `Start` do, so the event's wins.
;
; It is one run more and not the first tick's moved: easyrpg's frame after
; the transition runs `Player::Update` whole, right after the continuation.
;
; **What it does not do as any other tick**, by `BLACK_PASS`:
;
; * a `Teleport` asked for in it is taken here, with no fade: the next map is
;   loaded in the same black and has its own pass —`load_requested` loops on
;   the carry—. Up to the chain's budget, `jumps_left`; past it the jump
;   stays pending for the first tick, whose `events_handle_jump` knows what
;   to do with no budget;
; * an `EraseScreen` does nothing —"EraseScreen commands performed during
;   pre-update don't stick"—, and a `ShowScreen` over an erased screen gives
;   the fade under way its transition: see teleport_transition.s;
; * what opens a scene —a battle, a shop, the save screen, a menu, the Game
;   Over, the inn's night— waits on its command for the first tick, as RM2k
;   calls the scene "when transition is done": `scene_waits`;
; * a big picture needs the window built before it goes over it: `tail_now`.
;
; Returns with the carry set if there is another map to load, or the hero to
; move, with `fade_kind` saying which, as `events_tick` would leave them.
.pushseg
.segment "FARBSS"
BLACK_PASS: .res 1              ; 1 while it runs
SONG_HELD: .res 1               ; 1 while the map's song waits: `song_hold`
.popseg

; The song about to start waits on its first note for the pass to end:
; RM2k asks for the map's and for the event's in the same frame, and only the
; last is heard. Here the pass, with a track to open or samples to upload,
; takes some frames, and the first one was heard in them: 80 ms of Vampires
; Dawn's `Cemetary`. The stream waits by `SONG_HELD`, which `music_tick`
; asks, and the MSU-1's track paused: `msu_track_on` starts it so. **Before
; the start**, with the last song already silent: until 2026-12-17 it was
; after, and an `irq_music` between the two let the first notes out, to ring
; through the whole pass —`test_song_hold.py` in the test game—. Never with
; the song that goes on from the last map, which must not stop. `black_pass`
; lets it go, whichever song it is by then, and everyone who calls this one
; goes through it. Keeps A, the song.
.proc song_hold
.a8
.i16
    pha
    lda #1
    sta f:SONG_HELD
    pla
    rtl
.endproc

.proc black_pass
.a8
.i16
    lda #1
    sta f:BLACK_PASS
    CALL0 map_events
    jsl f:load_poll_if          ; a frame gone by is one of the black's too
.if ::COLLISION_ELSEWHERE
    jsl f:collision_here        ; as in the loop, before the events move
.endif
    CALL0 move_events           ; not `animate_still`: its clock is stopped
.if ::COLLISION_ELSEWHERE
    jsl f:collision_queue
.endif
    jsl f:load_poll_if
    lda #0
    sta f:BLACK_PASS
    lda f:jump_has
    beq stays
    lda f:jumps_left
    beq stays                   ; no budget: the first tick's
    dec a
    sta f:jumps_left
    lda #0
    sta f:jump_has
    rep #$20
.a16
    lda f:jump_x
    sta f:entry_x
    lda f:jump_y
    sta f:entry_y
    lda f:jump_map
    sta f:fade_map
    cmp f:map_current
    sep #$20
.a8
    beq same                    ; `sep` does not touch Z
    lda #FADE_JUMP
    bra other
same:
    lda #FADE_SAME
other:
    sta f:fade_kind
    sec
    rtl
stays:
    lda f:SONG_HELD             ; the song: see `song_hold`
    beq not_held
    lda #0
    sta f:SONG_HELD
    php
    sei                         ; a fade the events began stops the track in
    lda f:MSU_PLAYING           ; `irq_music`, and it must not come back
    beq no_track
    lda #$03                    ; play and repeat
    sta f:MSU_CONTROL
no_track:
    plp
not_held:
    ; The tint and the tiles it changed. With the load's tail still to come
    ; there is nothing to do: it builds the window from the grid and tints
    ; with what there is then. Else —a jump inside the same map, the title's
    ; load, or a big picture, which did the tail— now, with the screen off.
    lda f:LOAD_DEFER
    beq at_once
    lda f:LOAD_TAIL
    cmp #4
    bcs at_once
    lda #0
    sta f:SUB_WANT
    bra tinted
at_once:
    lda f:SUB_WANT
    beq no_tiles
    lda f:BIG_FLAGS
    lsr a                       ; BIG_ON: the map is not on screen, and
    bcs no_tiles                ; `sub_bulk` waits for it
    lda f:brightness
    bne no_tiles                ; a boot with no title: on, and `sub_bulk`'s
    lda #0
    sta f:SUB_WANT
    CALL0 fill_window
no_tiles:
    lda f:tint_pending
    beq done
    CALL0 apply_tint            ; CGRAM, in the next vblank
tinted:
    lda #0
    sta f:tint_pending
    sta f:tint_half
done:
    clc
    rtl
.endproc

; The end of the title's load: the map's events, once, before it shows and over
; its song, with the OAM built. `brightness` at zero tells `black_pass` that
; the screen is off, as it is. Here and not in title.s, whose bank is full in
; some cartridges.
.proc title_arrival
.a8
.i16
    stz brightness
    CALL0 arrival_pass
    lda #BRIGHTNESS_MAX
    sta brightness
    CALL0 flush_video
    rtl
.endproc

; All of the load's tail, from inside the pass in the black and before the
; load is over: for the big picture, which goes over the window it builds.
; Nothing outside the pass. Clobbers A, X and Y.
.proc tail_now
.a8
.i16
    lda f:BLACK_PASS
    beq out
    lda f:fade_kind
    pha
    lda #0
    sta f:fade_kind             ; `tail_pump` waits for the load by it
    jsl f:tail_pump_l
    pla
    sta f:fade_kind
out:
    rtl
.endproc
.popseg

.pushseg
.segment "FAR3"
; --- the tail of a load, in the fade's black ticks ----------------------------
;
; Inside a fade, `enter_map_no_events` leaves for later what only the screen
; needs and the screen will not show until the fade comes up: the 64
; columns of the window —with the tilemaps cleared first and the
; panorama's ring and the painted slots after— and the tint. The black
; ticks after the load are idle, and here they do it, a step at a time,
; while the frame has room: the screen is put in forced blanking for the
; VRAM writes, which with the brightness at zero shows the same black,
; and the tint goes to CGRAM in the next vblank by `tint_ready`, as an
; event's does. On the last black tick whatever is left is done at once,
; so the ramp up shows the map whole, as it always did; and the cut, which
; has no black ticks, does it all on the load's own tick. Measured on
; 2026-10-18: four to eight frames of every load were these.
;
; `LOAD_TAIL` is the step: 0 the tilemaps, 1 the columns, 2 the ring and
; the slots, 3 the tint, 4 done. Only after the load —`fade_kind` back at
; zero— and only while `LOAD_DEFER` says the load was deferred.
.pushseg
.segment "FARBSS"
LOAD_TAIL: .res 1
TAIL_COL:  .res 2               ; the next column, in 8x8 cells
TAIL_LEFT: .res 1               ; and how many are left
.popseg

; How far into the frame a step may still start, by its weight: a column is
; some fifteen to thirty lines; the rest only at the top of a tick.
TAIL_LINE_COLUMN = 150
TAIL_LINE_STEP   = 30

; One frozen tick's worth of the tail, with C set; all of it, with C clear.
; A8, I16; clobbers A, X and Y.
.proc tail_pump
.a8
.i16
    php                         ; C: timed, which `tail_room` reads here
    lda f:LOAD_DEFER
    beq none
    lda f:fade_kind
    bne none                    ; the load has not happened yet
    lda f:LOAD_TAIL
    cmp #4
    bcc some
none:
    plp
    rts
some:
    lda #$80
    sta f:INIDISP               ; black already: forced blanking for the DMAs
    lda f:LOAD_TAIL
    beq tilemaps
    cmp #1
    beq columns
    cmp #2
    bne tint
    jmp ring
tint:
    lda #TAIL_LINE_STEP
    jsr tail_room
    bcc out
    jsl f:apply_tint_l + FAST
    lda #1
    sta f:tint_ready            ; to CGRAM in the next vblank
    lda #4
    sta f:LOAD_TAIL
out:
    plp
    rts

tilemaps:
    lda #TAIL_LINE_STEP
    jsr tail_room
    bcc out
    jsl f:clear_tilemaps_l + FAST
    rep #$20
.a16
    lda f:win_col
    sec
    sbc #MARGIN_COLS            ; the same range `fill_columns` builds
    sta f:TAIL_COL
    sep #$20
.a8
    lda #WINDOW_COLS
    sta f:TAIL_LEFT
    lda #1
    sta f:LOAD_TAIL
columns:
    lda #TAIL_LINE_COLUMN
    jsr tail_room
    bcc out
    rep #$20
.a16
    lda f:TAIL_COL
    tax
    inc a
    sta f:TAIL_COL
    jsl f:window_column_l + FAST ; returns with A8
.a8
    lda f:TAIL_LEFT
    dec a
    sta f:TAIL_LEFT
    bne columns
    lda #2
    sta f:LOAD_TAIL
ring:
    lda #TAIL_LINE_STEP
    jsr tail_room
    bcc out
    jsl f:pano_fill
.ifdef paint_table
    jsl f:paint_load
.endif
    lda #3
    sta f:LOAD_TAIL
    jmp tint
.endproc

; `tail_pump` with no time limit, for `tail_now`, which is in a bank with more
; room: this one has a few bytes left in the fullest cartridges.
.proc tail_pump_l
.a8
.i16
    clc
    jsr tail_pump
    rtl
.endproc

; C set if a step may start: always when it is not timed —the C `tail_pump`
; pushed, at 3,s behind the return—, and otherwise at the top of the tick
; —the vblank that starts it— or before line A.
.proc tail_room
.a8
.i16
    pha
    lda 4, s                    ; the P `tail_pump` pushed, behind A and the return
    lsr a
    bcs timed
    pla
    sec
    rts
timed:
    lda f:STAT78                ; resets the counters' flip-flop: `tl_line`
    lda f:SLHV
    lda f:OPVCT
    xba
    lda f:OPVCT
    and #$01
    bne top                     ; past line 255: the vblank
    xba
    cmp #225
    bcs top
    cmp 1, s
    bcs late                    ; from line A on, no
top:
    pla
    sec
    rts
late:
    pla
    clc
    rts
.endproc
.popseg

; What the fade has to do on its first black frame: load the map, or move the
; hero if the jump was to the same one. It is done once and turns itself off.
;
; The screen is put in forced blanking by hand instead of waiting for vblank:
; `enter_map` writes VRAM and CGRAM by DMA and with the PPU drawing those
; writes are lost. It does not show, because the brightness is already zero.
.proc load_requested
.a8
.i16
    lda fade_kind
    beq ready
again:
    pha
    lda #$80
    sta INIDISP
    stz brightness              ; and let the next vblank leave it black
    pla
    cmp #FADE_SAME
    bne load
    jsr move_hero_to
    ; And the tint the page asked for on the jump's tick, which `event_tint`
    ; held while the screen went down: here, in the black, so the way up
    ; shows it. A load does it in `enter_map_no_events`.
    lda tint_pending
    ora tint_half
    beq made
    stz tint_pending
    stz tint_half
    jsr apply_tint
    bra made
load:
    ldx fade_map                ; what the new map allows: see map_access_enter
    jsl f:map_access_enter
    ; The new map's song is decided **before** loading it, because if it
    ; changes the playing one has to be silenced before `package_load`
    ; builds the package: that one leaves in place the samples of the song it
    ; says is playing, and the one about to be turned on needs them in their
    ; place. See `map_song_mute`.
    pha
    jsr map_song_mute
    sta f:MAP_SONG
    pla
    cmp #FADE_DOOR
    bne jump
    rep #$20
.a16
    lda fade_map                ; the index goes in sixteen bits
    jsr enter_map               ; the harness's: resets the jump cap
    sep #$20
.a8
    ; The hero appears standing still on the entry cell: `enter_map_no_events`
    ; cuts the step short, as it does for a jump.
    bra on
jump:
    rep #$20
.a16
    lda fade_map                ; the index goes in sixteen bits
    jsr enter_map_no_events
    sep #$20
.a8
    ; And the new map's automatic events, to the queue. The page that
    ; requested the jump keeps running —its code is in ROM and the cursor was
    ; saved— so these only start when it ends, which is RM2k's order:
    ; `Game_Interpreter_Map::OnMapChange` does not touch the interpreter's
    ; stack, only the event ids.
    ;
    ; They used to never be marked. The comment said they were queued "when
    ; this one ends" and nobody did it: after a teleport, the destination
    ; map's events never ran. Nothing saw it because the only test that
    ; teleported looked at the tint, which is set by the origin map.
    ; Today `enter_map_no_events` does it, inside its refresh.
on:
    ; And the map's song, with the package already uploaded: its samples came in
    ; it. It goes before any page of the new map runs, so a `PlayBGM` from an
    ; event wins over it, which is RM2k's order: `Game_Map::PlayBgm` runs when
    ; the map is set up, before its events. A parallel page's comes right
    ; below, in `black_pass`.
    ; At the level of the map's properties: see `bgm_level_map`.
    lda f:MAP_SONG
    cmp #$FF
    beq made
    jsl f:song_hold             ; until the map's events have run
    jsl f:bgm_level_here
    jsr music_start
made:
.ifdef TELEPORT_FACING
    jsl f:teleport_face         ; and where the jump asked him to face
.endif
::arrival_pass:                 ; the boot and the title come in here, with
                                ; their map loaded and its song started
    jsl f:black_pass            ; the map's events, once, before it shows
    lda fade_kind               ; neither touches C
    bcs again                   ; and a `Teleport` in it, in the same black
    stz fade_kind
    ; And OAM, which otherwise keeps the one of the map that was left. The
    ; loop does not rebuild it while the fade lasts —`build_oam` is one of the
    ; things it skips— so the ramp back up would draw the new map with the old
    ; sprites.
    jsr build_oam_settled
ready:
    rts
.endproc

; Moves the hero to (entry_x, entry_y) without touching the map. It is
; what a teleport that does not change map does: the event table, their
; positions, the routes that are running and the queued pages stay as they
; were.
.proc move_hero_to
.a8
.i16
    rep #$20
.a16
    lda entry_x
    sta tile_x
    asl a
    asl a
    asl a
    asl a                       ; the cell is 16 pixels
    sta hero_x
    lda entry_y
    sta tile_y
    asl a
    asl a
    asl a
    asl a
    sta hero_y
    lda #$FFFF
    sta entry_x                 ; consumed
    sep #$20
.a8
    stz step_left               ; a step halfway along is cut short
    stz moving
    jsr menu_forget             ; and a menu request too: `MoveTo`
    jsl f:encounter_move        ; and the distance walked, which is the other thing it erases
    ; And the leader's graphic, whatever a route's command 34 gave him:
    ; `MoveTo` ends with `ResetGraphic`, on the same map too. Frozen World's
    ; plate menu jumps inside map 2 from the slots back to its first screen,
    ; and the cursor kept the plate there instead of Lutine. The graphic may
    ; bring colours of its own into the leaders' palette: `apply_tint`
    ; rebuilds them, as after a party change.
    jsr pick_hero_graphic
    jsr apply_tint
    jsr pan_recentre            ; the camera on him: `MoveTo` sets the map's position
    jsr follow_camera
    jsr fill_window             ; the camera jumped: the tilemap is filled again
    jsr init_hero_ptr
    rts
.endproc
