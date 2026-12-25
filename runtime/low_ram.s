.segment "BSS"
; Bank 0's RAM written so far. **A new variable does not go at the end of
; this file**: it goes in its subsystem's, with `.pushseg`, `.segment "BSS"`
; and `.popseg`, and the linker places it the same. Two branches that each
; add one at the end of the same file collide even if they never touch the
; same subsystem. What is here stays, because moving it moves the ROM and
; some of it is cleared or saved as a block. See far_ram.s, which says the
; same for far RAM.
; How many passes of the loop went by with the world frozen by a fade. The map
; animations —the ChipSet's and that of the ones that animate standing still—
; count `ticks` **minus** these, so they do not advance while the screen
; fades, and that is what easyrpg-player does: during a transition
; `Player::Update(false)` does not call `IncFrame`, and the `GetFrameCounter`
; that `tilemap_layer.cpp:288` looks at stays still. `ticks` cannot be
; stopped there: it is the fade's own clock and the harness's. Without counting
; them, the water came out of a teleport seventy ticks ahead in phase.
frozen_ticks: .res 2


; Two bits per event, instead of a queue. `FLAG_AUTO` says whether the event's
; active page is an autorun that compiled —the refresh redoes it— and
; `FLAG_WAIT` is EasyRPG's `waiting_execution`: who has a page waiting its
; turn, whether it was put there by the autorun sweep, the action button or a
; touch.
;
; They replace a queue of eight pointers that filled up and dropped. One bit
; per event cannot overflow or mark the same one twice, which is exactly what
; makes it possible to re-mark every frame. Both bits go in the same table and
; not in two: 128 more bytes did not fit in the 7680 of RAM.
ev_flags:     .res EV_MAX
waiting_n:    .res 1     ; how many are waiting, so as not to sweep 128 bytes for nothing
ev_running: .res 2       ; which event the running page belongs to, or $FFFF
only_auto:    .res 1     ; the short pass of `pick_autostart`
auto_n:       .res 1     ; how many events have an active autorun
refresh_frame: .res 1    ; a refresh in the middle of a command left the long pass
rp_ev_prev:   .res 2     ; the previous page's event, in the refresh
boots:        .res 1     ; budget of pages per frame; see STARTS_MAX
port0: .res 1

; What `flush_video` writes to INIDISP at the end of the vblank: the master
; brightness from 0 to BRIGHTNESS_MAX. Nobody else writes it, and the why is in
; `on`. It goes in the BSS and not in the direct page because it is
; touched once per frame, in no tight loop —and the zero page is full—.
brightness:  .res 1

; `FadeOutBGM`: if one is running, how much volume is left —from 65535 down to
; zero— and how much it drops per frame. The converter emits the step; see
; `events.fade_step`. `bgm_fade` is 1 while it runs, and 2 while a song fades
; in instead, its level going up by the step: see `bgm_fade_in_start`.
bgm_fade: .res 1
bgm_level:   .res 2
bgm_step:    .res 2
dsp_value:   .res 1     ; scratch for the track's fade: see `bgm_fade_tick`

; The camera moved without the hero: `PanScreen`. Where it is and where it is
; going, both in 1/16 pixel and signed, and how far it moves per frame.
; `pan_px` and `pan_py` are the same already reduced to whole pixels, which is
; what `follow_camera` adds: it is computed once per frame in `pan_tick` and
; not on each use.
pan_x:      .res 2
pan_y:      .res 2
pan_dest_x: .res 2
pan_dest_y: .res 2
pan_step:   .res 2
pan_px:     .res 2
pan_py:     .res 2

; A teleport's fade. See `fade_tick`.
fade:         .res 1    ; whether one is running
fade_base: .res 1       ; the low byte of `ticks` when it started
fade_kind:    .res 1    ; what has to be done on the black frame, and is no longer
fade_map: .res 2        ; to which map, for the two cases that load
FADE_NOTHING   = 0      ; already done
; `FADE_DOOR` is the only one that **no path in the ROM asks for**: the
; harness writes it from outside —`Session.go_to_map`— to plant the game on
; any map, and that is why it wants the whole `enter_map`, with the jump
; budget restored, and not the path of a chained jump. It is called that
; because it was what a door asked for when doors had a table of their own;
; today they go through the interpreter and ask for `FADE_JUMP` like any
; other teleport. Deleting it takes away the tests' way of starting on a map
; that is not the cartridge's.
FADE_DOOR = 1           ; the harness's: `enter_map`, with its jump cap
FADE_JUMP      = 2      ; a Teleport to another map
FADE_SAME      = 3      ; a Teleport to the same one: just move the hero

; The hero's forced move route: the pointer to its first command, inside the
; bytecode, just like an event's. Until 2026-09-27 it was copied here, into a
; 32-byte buffer, and whatever did not fit was silently lost: the one for the
; race's bridge is 50 commands and the car stopped halfway, and with sounds
; inside move routes —which carry two bytes of operand— the cut could land in
; the middle of one. The bytecode lives in the ROM and is not going anywhere.
; It does not go in the direct page, which is where `lda [ptr], y` needs it,
; because there is no room left there: `hero_command` copies it to
; `route_ptr` to read.
hero_route:  .res 3
; The frequency of the move route set on the hero, and the one the OP_ROUTE
; being read carries. It is RM2k's stop counter: see `route_after_step`.
route_freq:   .res 1
route_freq_op: .res 1

; The message window. `msg_open` is whether one is on screen, and the other
; two are requests the main loop handles at the end of the frame, with the
; screen off: the tilemap cannot be written with the PPU drawing.
;
; They go here and not in the zero page because they are not touched in any
; tight loop, and the text compositor needs the zero page.
msg_open: .res 1

; Whose message is on screen: the parallel event that opened it, or $FF if the
; foreground opened it —or if there is none—. It is easyrpg's
; `_state.show_message`, which there is a field per interpreter and here one
; is enough because there is one message at a time. `op_message` writes it by
; copying `pair_ev`, which is $FF outside the parallel loop. A choice and an
; `InputNumber` too —`pick_claim`—, and with theirs it also says whose page
; is answered: see `pick_enter`, in number_input.s.
msg_owner:   .res 1

; Whether the foreground's page closed a box **on this tick**: an A, a `\^`,
; a choice picked or a number entered. RPG_RT starts the close then and lets
; the foreground interpreter, which runs right after it on the same frame,
; take the window back: a message, a choice or a number the page reaches
; before ending the frame opens in the window still up, and only its text
; changes (easyrpg's `close_started_this_frame` in `GetAllowNextMessage`,
; `window_message.h`; the `SetOpenAnimation(0)` of a window still visible in
; `StartMessageProcessing`). `events_tick` clears it on entering and
; `msg_keep`, in message_place.s, reads it. Not the parallels': theirs is
; `CanShowMessage(false)`, which never takes a closing window. And a screen
; the page opens on that tick clears it: `scene_waits::opens`.
msg_held:    .res 1

; The compositor's state. A message does not appear on the frame it is asked
; for: it is composed MSG_CHARS characters per pass of the loop, line by line,
; and only when it is whole does the HDMA get turned on.
;
; The per-pass budget is not an optimization but what keeps the game's pace:
; if a pass overran the frame, `wait_vblank` would catch the next one and the
; hero would walk at half speed.
msg_state:   .res 1     ; 0 idle, 1 composing, 2 ready, 3 a typed box's last `\!`
                        ; waits for its key: see message_pace.s
msg_line:    .res 1     ; which line is being built
msg_lines:   .res 1     ; how many the message has
msg_col:     .res 1     ; which character it is on
msg_length:  .res 1     ; how many the line has
msg_primed:  .res 1     ; whether the buffer already has the line's background
msg_upload:  .res 1     ; whether there is a line ready to upload to VRAM
msg_waited:  .res 1     ; how many vblanks that line missed: the next
                        ; one gives it the room, and from `WAIT_CEILING`
                        ; on it goes up under forced blank, see `upload_line`
vb_forced:   .res 1     ; 1 while `flush_video` has the screen in forced
                        ; blank for the window's writes: `vblank_line`
                        ; says they fit. See `WAIT_CEILING` in vblank.s
tl_on:       .res 1     ; whether a screen's text layer was ever opened:
                        ; `wait_vblank` lets it typeset only then, since its
                        ; RAM starts with garbage. See `text_layer.s`
msg_x:       .res 2     ; where the next letter starts, in pixels inside the
                        ; window: each letter adds its own advance, since the
                        ; font is not fixed-width. Not in the zero page with
                        ; the `comp_*`: those are recomputed per letter and
                        ; others borrow them —the rain, every frame—, and this
                        ; lives the whole line, across frames

; The line being composed: two rows of cells by 30 columns, in the console's
; tile format. The 48 extra bytes are so the last character's mask can write
; its second column without going out: it always writes zero there, but
; reading and writing outside the buffer would be stepping on someone else.
text_buf:    .res (WINDOW_TEXT_COLS * 2 * 32 + 48)

; The window's two HDMA tables. They live in RAM because which stretches are
; the window's depends on where `MessageOptions` put it and, without the
; background, on which of its lines have text: see `msg_hdma_build`, in
; message_place.s. At the bottom with the frame, which is RM2k's default:
;
;   hdma_sc    [127][BG2SC map] [17][BG2SC map] [80][BG2SC window] [0]
;   hdma_ofs   [127][hdma_ofs_map] [17][hdma_ofs_map] [80][hdma_ofs_window] [0]
;
; The top 144 scanlines go in two entries because an entry's line counter is
; 7 bits and does not reach 144.
;
; `hdma_ofs` is **indirect**: each entry points at the four bytes of BG2's
; scroll —HOFS and VOFS, low byte first— of its kind, the camera's or the
; window's, so the camera is written once per frame and not once per
; stretch of the map. See `build_hdma`.
;
; At most six entries a table: without the frame, with its four lines
; alternating, the window's stretches are two and the map's three, and only
; one of those can pass 127 lines, because two would be more than the
; screen's 224. With the frame there are three stretches, and three entries.
HDMA_ENTRIES = 6
hdma_sc:  .res HDMA_ENTRIES * 2 + 1
hdma_ofs: .res HDMA_ENTRIES * 3 + 1
hdma_ofs_map:    .res 4         ; the camera's, or a panorama's: see `pano_hdma`
hdma_ofs_window: .res 4         ; the window's, which does not move

; OAM is built in RAM and sent whole by DMA every frame. It is simpler than
; writing single entries, and it is what will be needed when there are NPCs.
; It is 128 objects of four bytes plus a small table of two bits per object.
oam:      .res 512
oam_high: .res 32

; The VRAM upload queue: what has to be uploaded in the coming vblank and
; cannot be uploaded now. Each entry is three bytes of source in the cartridge
; and two of destination in VRAM words, and what gets uploaded is always a
; pose: its mask and the tiles that draw, in runs along the four rows of the
; name grid a 32x32 object takes, and the slot's tiles it leaves empty
; zeroed. Up to VQ_PER_FRAME per vblank; the rest waits for the next,
; and whoever queued it learns it did not fit and asks again. The last entry
; is kept for the hero, who goes in front. See `vram_queue`,
; `vram_queue_hero` and `vram_drain`.
VQ_MAX = 8
VQ_PER_FRAME = 5
VQ_STRIDE = 5
vq_n:      .res 1
vq:        .res VQ_MAX * VQ_STRIDE
vq_src:    .res 3
vq_dest:   .res 2
vq_done: .res 1
; The hero pose that is in VRAM, or $FF if whichever is due has to be uploaded.
hero_pose_vram: .res 1
hero_pose:      .res 1

; The map strips are built here outside the vblank and uploaded from here when
; the next one starts, just like OAM. Building them inside the vblank would not
; fit, and writing them to VRAM outside it would show them half done.
;
; A column is the window's 32 cells; a row, the 64. They are indexed by slot,
; not by map cell: that way the buffer's order is exactly the order VRAM wants
; them in and each strip comes out of one DMA.
; The four in a row and in this order: `clear_tilemaps` clears them in one
; go, and `push_one_row` and `push_one_column` reach the upper layer's by
; adding the other's length, instead of carrying two pointers.
strip_col:  .res WINDOW_ROWS * 2
strip_col2: .res WINDOW_ROWS * 2
strip_row:  .res WINDOW_COLS * 2
strip_row2: .res WINDOW_COLS * 2

; The strip `push_strips` is uploading, while it lasts: where it comes from and
; where it goes. They exist because there are **two** per axis and not one
; —see `stream_map`— and writing the DMA block four times with different
; addresses was four copies of the same code.
strip_vram: .res 2      ; the VRAM word where it starts
strip_of:   .res 2      ; and where it comes from, the low sixteen bits
strip_bank: .res 1      ; in which bank: 0 this pass's, $7E the spare
; And where the spare ones go, which is the same as `col_addr` and `row_addr`
; for the others. In the BSS and not in the direct page like their twins
; because there are three bytes left there, measured with a `.res` in the
; segment.
col_addr_b: .res 2
row_addr_b: .res 2

; The `TileSubstitution` table: which block is drawn in place of which. It is
; the only part of the map that can change while running —the grid lives in
; the cartridge— and that is why the substitution is not written anywhere but
; looked up when reading each cell: see `cell_replaced`.
;
; **It lives as long as the loaded map lives, not as long as the tilemap
; window.** It is cleared when loading a map and not when refilling the
; window. That way it matches what RM2k does —the substitution applies to the
; scene's spriteset, so it is lost when the map is reloaded— and is also
; correct on returning from a battle, which refills the window without loading
; anything.
;
; `SUB_MAX` is also written in `rm2k-snes/convert/src/convert.rs`, which is the one
; that says which maps can ask for more: here there is no way to report that
; it went over, and the pairs past it are not set. A test beside it compares
; the two.
;
; The table is in far RAM since 2026-12-19, and holds 32 where it held 16:
; Unterwegs in Düsterburg has a cave that changes 22 blocks, and here a pair
; costs four bytes of the room the console has least of.
SUB_MAX = 32
sub_n:      .res 2      ; how many pairs are set, **in bytes**
.pushseg
.segment "FARBSS"
sub_key:    .res SUB_MAX * 2
sub_value:  .res SUB_MAX * 2
.popseg
; What `op_tile_sub` needs while it applies an instruction. It does not go in
; `temp`, which is four bytes and half the interpreter already uses.
sub_remain: .res 1      ; pairs left in this instruction
sub_of:     .res 2      ; the block going out and the one coming in, of the current pair
sub_a:      .res 2
sub_has:    .res 2      ; whether some key already was the one going out
; How many columns of the window are left to redo after a substitution.
;
; It is needed because **the tilemap in VRAM does not rewrite itself**:
; `stream_map` only builds the column and the row the camera uncovers, so a
; substitution with the camera still would not show until walking. What the
; screen shows goes up at once —`sub_bulk`, in map_window.s—, and this is
; what is left: the margins the screen shake uncovers, one column a frame
; and only on frames where the camera did not take its own, over the 41 of
; `fill_window`'s range from its left. On a map that loops it is still the
; whole window, the 64, as it was for every map until 2026-11-20: the screen
; changed in a sweep, one column a frame.
sub_refresh: .res 2

; The loaded map's NPC table. It is the only one of the map tables that is
; copied to RAM instead of read through a pointer, and for a concrete reason:
; build_oam walks it with an index and at five different offsets, so with
; `lda table, x` it takes one instruction per field and with a pointer it takes
; three. Copying it costs one loop per map load (`load_npcs`) and fits easily: the map with
; the most NPCs in the whole game has 89, and 127 fit here, which is the cap
; OAM imposes.
npc_buf:  .res NPC_MAX * NPC_STRIDE

; Where each of the map's events is, in cells, by table index. It is copied
; from the ROM when the map loads, like the NPC one, and for a reason that is
; not convenience: **a forced move route changes it**, and the next move route
; on the same event starts from where it left off. There is a page in this
; game that sends the same event walking nine times.
;
; The whole map goes and not only the events with a graphic: half the move
; routes in this game fall on invisible events, which are not drawn but do
; take time, and that time is what `ProceedWithMovement` waits for.
ev_pos_buf: .res EV_MAX * EV_STRIDE

; The forced move routes running on events. One slot per move route and not
; per event: there are few at a time —the page that sends the most walking
; moves four— and that way the table does not depend on how many events the
; map has.
;
;   +0  event      the event's index, or $FF if the slot is free
;   +1  ptr        24-bit pointer to the first command, in the bytecode
;   +4  n          how many commands it has
;   +5  i          which one it is on
;   +6  moved      whether this frame was part of a step, which is what
;                  advances the walk cycle. `plant_event` sets it too, for
;                  `slot_rests`
;   +7  frames     how many frames the current step has left
;   +8  facing     which way it faces, or $FF if the move route has not
;                  turned it yet: then the direction its page carries holds
;   +9  wait       the frames left in a `wait`
;   +12 flags      bit 0 goes through walls, bit 1 animation stopped, bit 2
;                  its page's graphic is fixed, and bit 6 its page always faces
;                  the same way: see `animation_type_into_slot`;
;                  bit 4 its forced route repeats and bit 5 it walked a lap,
;                  `ROUTE_EV_REPEATS` and `ROUTE_EV_LAPPED`; and bit 3
;                  its page's own skips what blocks it, `ROUTE_PAGE_SKIPS`
;   +13 jump       what is left of the current jump, 0 if there is none
;   +14 jump_dx   and where it started from, in cells and signed
;   +15 jump_dy
;   +10 step       which point of the walk cycle it is on
;   +11 timer      how many frames until the next frame
;
; The stride is 16 and not 9 so the slot is indexed with four shifts instead
; of a multiplication.
; The slot's fields: +0 the event, +1..+3 the pointer to the commands, +4
; how many, +5 which one it is on, +6 whether it moved this frame, +7 what the
; step has left, +8 which way it faces, +9 the wait, +10 and +11 the animation,
; +12 the flags, +13 what the jump has left and +14/+15 where it started, +16
; the frequency, +18 the route's flags —bit 7 its page turns in place, see
; `spin_step`—, +19 its row in `npc_buf` plus one, remembered by `slot_npc`,
; +20 its page, and +24 to +29 what its page walks by itself, and where it was,
; to go back to when a forced route ends: see `page_into_slot`. The stride is a
; power of two out of habit; there is room to spare.
ROUTE_EV_STRIDE = 32
ROUTE_FIXED_GRAPHIC = $04       ; in +12
ROUTE_PAGE_LOCKS = $40          ; in +12
ROUTE_EV_FREE = $FF
ROUTE_EV_NO_FACE = $FF      ; in +8: the move route has not turned it yet
route_ev: .res ROUTE_EV_MAX * ROUTE_EV_STRIDE
; How many of the twelve are worth looking at: the highest one used since the
; map was loaded, plus one. **It does not go down** when one is freed, and it
; does not need to: a slot that was never taken has $FF at +0, so searching
; beyond it cannot find anything.
;
; It exists because of `event_slot`, which runs **once per parallel
; event per frame** and always walked all twelve. In the Lazer Teeth HQ there
; are eleven events with a parallel page and **a single slot in use**: that was
; eleven walks of twelve to find one, and with that the loop overran the frame.
; It is one byte because exactly one was left in bank 0's BSS.
route_ev_cap: .res 1

; The running flashes. One slot per flash:
;
;   +0 target   0 the hero, or the event's index plus one; $FF free
;   +1 r, +2 g, +3 b   the color, from 0 to 31
;   +4 strength, +5 frames, +6 k
;   +7 the CGRAM entry of its palette if it is waiting for the vblank in
;      FAR_FLASH_PAL, or 0. It is never zero otherwise: the sprite
;      palettes start at 128
;
; The stride is eight so the slot is indexed with three shifts.
FLASH_STRIDE = 8
FLASH_FREE = $FF
flash_ev:  .res FLASH_MAX * FLASH_STRIDE
; What `flash_direct` needs while it builds the palette.
flash_alpha: .res 1
flash_slot: .res 2
flash_slot_ofs: .res 2
flash_pal_at: .res 2    ; where in FAR_FLASH_PAL, in bytes: its slot's

; The cell being queried, for `cell_ptr` and `cell_allowed`. It goes here
; and not in the direct page because it is read with absolute addressing,
; which is enough: only what is used as a pointer with `[dp], y` has to be in
; the direct page, and there are twelve bytes left there, counted.
cell_x:   .res 2
cell_y:   .res 2
; How many events the map has —to look them up by cell— and which one is being
; looked at. They go here and not in the direct page because they are read
; with absolute addressing.
ev_total:   .res 2
ev_sought: .res 2
; Which trigger is being looked for: the action button or the touch. Both use
; the same search —a cell's event and its active page— and only what trigger
; it has to match changes.
trigger_sought: .res 2
; The row of the NPC being refreshed, and where it lands in pixels.
npc_row: .res 2
npc_px:   .res 2
npc_py:   .res 2
; The two rows being compared or swapped.
cmp_a:    .res 2
cmp_b:    .res 2
slot_frames: .res 1
slot_facing:  .res 1
slot_step:    .res 1
; The two current directions. They are two bytes with the high one at zero
; because they are used as an index, and X and Y are sixteen-bit: a one-byte
; `ldx dir` would pick up the next byte along with it. `route_dir` is the one of
; the command being executed and has to survive the call that uses `cell_dir`.
route_dir: .res 2
cell_dir: .res 2
; What command 34 takes from the map's table: which character the poses will
; come from —$FF is "hide the row"— and with which palette.
gfx_k:    .res 1
gfx_pal: .res 1
; What a diagonal step needs while it tries its two L's: the two components,
; and the cell it starts from, because `cell_allowed` works on
; `cell_x`/`cell_y` and it has to be moved to the elbow and back.
diag_v: .res 1
diag_h: .res 1
; And the pose a diagonal's turn starts from, already resolved: +8 may still
; hold ROUTE_EV_NO_FACE.
diag_facing: .res 1
diag_x: .res 2
diag_y: .res 2

; The timer. The frames are not kept whole but split into seconds and the
; remainder within the second, and that is not an optimization: it is what
; avoids dividing by 60 every frame. Counting one down is `sub - 1`, and when
; `sub` wraps around a second goes down; the timer being at zero is
; `timer_sec = 0`, which is the same as `Game_Party::UpdateTimers`'
; `frames / 60 == 0`.
;
; The colon blinks with `sub`, which is `frames % 60`.
timer_sec:  .res 2
timer_sub:  .res 1
timer_active:  .res 1
timer_visible: .res 1
; Nonzero if some page of this map asks for the timer —the fire of map 312—:
; `conditions_ok` sets it when it reads that condition, and the map load
; clears it. Then the second changing asks for the refresh, which is what
; `Game_Party::UpdateTimers` does on every map.
timer_watch: .res 1
; The four digits already separated, from minutes to seconds. They are
; recomputed when the second changes and not every frame: dividing by 60 and
; by 10 sixty times a second would be work for nothing.
timer_dig:  .res 4
; And what `glyph_oam` keeps track of while it draws the counter: which of
; the glyph's two halves, and which glyph it is.
timer_half: .res 1
timer_glyph: .res 1
; The counter —see `op_counter`—: whether it is on screen, the top-left
; corner of its number, and its two glyphs, the tens being $FF under ten.
counter_visible: .res 1
counter_x:       .res 1
counter_y:       .res 1
counter_tens:    .res 1
counter_ones:    .res 1
; The size the next object goes out with, already shifted into its place in
; OAM's small table: $02 is the characters' 32x32 and $00 the digits' 8x8. It
; is the only thing the two OBSEL sizes need to tell apart.
obj_big:     .res 1

; The party's gold, 24 bits because RM2k's cap is 999999. It is not shown
; anywhere yet —the menu does not exist— but the gold branch of
; `ConditionalBranch` asks about it, and `ChangeGold` moves it. The switches,
; which were next to it until 2026-10-15, are in switches.s.
gold:     .res 3

; The screen tint scales each channel by the same factor for every color, so
; instead of doing the computation 256 times it is done 32: one table per
; channel, indexed by the 5-bit value it had.
; The tint's saturation, in the same units as the other three. It goes in the
; BSS and not in the direct page —where `tint_r`, `tint_g` and `tint_b`
; are— because it no longer fits there: only what is used as a pointer with
; `[dp], y` has to be there, and there were twelve bytes left, counted.
; What the hero's forced move route carries besides the cursor. It goes in the
; BSS and not in the direct page —where `route_i` and `route_n` are— because it
; no longer fits there: only what is used as a pointer with `[dp], y` has to be
; there.
route_crosses: .res 1   ; walk_everywhere: the move route ignores collision
route_anim_for: .res 1  ; stop_animation: the pose stays on the middle one
route_jump:  .res 1     ; what is left of the current jump, 0 if there is none
; `lock_facing`: nonzero after a 26 of a hero route, until a 27. It outlives
; the route and the map, as `party_location.lock_facing` does: see
; `try_toward`. It goes in the save too, as there: a hero route cut before
; its 27 leaves him locked for good —map 109's mirador does, at speed 3—, and
; the save point can come after.
hero_lock:   .res 1
; RM2k's `direction` of the hero, where `hero_dir` is its `facing`: the way it
; last tried to go, which the action key looks at —`CheckActionEvent` reads
; `GetDirection`—. The two only part while `hero_lock` is on, and that is the
; only time it is read: `lock_hero` copies `hero_dir` into it, and every
; turn after that —`try_toward`, the `face_*`, a jump— writes it too.
; Without it a locked hero could only talk to what he was drawn facing: at
; speed 3 the mirador of map 109 leaves Talan locked —in RM2k too, measured
; in the original— and then he could not talk to Emily in her house.
hero_heading: .res 1
; `PlayerVisibility`: nonzero while the hero's sprite is not drawn. Only the
; drawing goes —he keeps his cell, blocks and triggers, as RM2k's `Game_Player`
; does with `SetSpriteHidden`—. It outlives maps and goes in the save.
hero_hidden: .res 1
; The hero's transparency, 0 to 7, which a route's 40 and 41 raise and lower:
; he is drawn while it is under 4, as the events —see `ev_transparency`—. It
; outlives maps and goes in the save, as RM2k's `Game_Player`'s; RM2k sets it
; back to the leader's sprite's when the party's graphic is set up again, and
; no actor of the eight games is transparent, so here it only starts at 0.
hero_transp: .res 1
; The transparency from which a character is not drawn. RM2k's opacity is
; `(8 - level) * 32 - 1` —255, 223, 191, 159, 127, 95, 63, 31— and never
; zero. The console draws the character while it is half opaque or more and
; hides it from there: an object half mixed with the map is colour math, which
; was tried for translucent events and left out —"Colour math for translucent
; events" in `optimizations/tried-and-left-out.md` in the book—. A translucent
; page starts at 3, which is still drawn —its graphic is baked against its
; cell, see `decorate_translucent` in the converter—, and one 40 hides it.
TRANSP_HIDDEN = 4
; `ruta_salto_dx` and `ruta_salto_dy` lived here and nobody read them; their
; extra byte is what pays for the sixteen-bit `fade_map`.
; On while a step of a move route that goes through walls is being tried.
; `can_leave` and `can_enter` look at it, and the pad walking uses them too:
; that is why it lives here and not inside the move route.
crossing: .res 2
; Who is trying a step or a jump, to collide with the others: the event's
; index, or HERO_WALKER. And the layer of its active page, or $FF if it has
; none, which is an event that is not there —`IsActive()`— and collides with
; nobody. `prepare_walker` sets them for an event and `hero_blocked` for the
; hero, and `move_events` gives them back to the hero when it finishes, so
; outside an event's move route they always say "the hero".
walker:      .res 1
walker_layer: .res 1
; The passage bits that the tile `walker` is drawn with **blocks**, if it is on
; the lower layer, and 0 for everyone else. It does not stop it from leaving its
; cell, but going that way it collides with the hero's layer: `self_conflict`
; in EasyRPG's `CheckOrMakeWayEx`. `prepare_walker` clears it and
; `pass_with_event`, which finds it on its own cell, sets it.
walker_blocks: .res 1
; Which layer the page `read_page` just read is on. It goes here and not
; with the other `pg_*` because the direct page is full —257 bytes in 256 with
; this one inside— and it is read with absolute addressing, which is enough.
pg_layer:    .res 1
; And its own move route, the one it walks by itself: the flags —bit 0 it has
; one, 1 it repeats, 2 it skips what is blocked, 3 it always faces the same
; way, 4 the animation keeps going while still—, the frequency and the speed,
; and where its commands are and how many. The speed goes on every page, with
; a move route or without one: it is what a forced move route on the event
; uses, as in RM2k.
pg_flags:    .res 1
pg_tile:     .res 1     ; +20..+23: what the page draws, see read_page
pg_attr:     .res 1
pg_pose:     .res 1
pg_pass:     .res 1
; The cell `pass_with_event` looks at.
pass_x:      .res 2
pass_y:      .res 2
; Whether any NPC row on this map can impose its passability bits (+15 other
; than $FF): 0 none, the event plus one if only one event's row can, and
; PASS_SEVERAL past one —see hero.s—. `pass_look` sets it when the map loads,
; and the refresh does when a page with a tile graphic brings them; it is not
; cleared until the next map, so it can say yes too often, never no too
; often. With zero, `pass_with_event` does not walk the table.
pass_has:    .res 1
pg_freq:     .res 1
pg_speed:    .res 1
pg_route:    .res 3
pg_route_n:  .res 1
; +24..+27, the condition on a variable, is not copied: `conditions_ok` reads
; it from the table, which is the only one that looks at it. The BSS is full.
; That a switch or the party changed and which page is active on each event
; has to be looked at again: `page_routes`, at the start of the next frame.
refresh:     .res 1
; What `page_routes` gathers: the active page of each event with its own
; move routes, by its offset in the table; $FFFF if the event has no move
; routes and $FFFE if it has them and no page qualifies.
pick_by_ev: .res EV_MAX * 2
rp_ev:       .res 2
slot_px:     .res 2
slot_dir:    .res 1
HERO_WALKER = $FF
HERO_LAYER_INDEX = 1
; The cell it wants to enter, and what `cell_blocked` is looking at.
dest_x:      .res 2
; Where `build_row` is: the column it builds, signed, and how many of the 64
; it has left.
row_col:     .res 2
strip_total: .res 2
dest_y:      .res 2
other_ev:    .res 1
swap_a:      .res 1
swap_b:      .res 1
; The screen shake: where it is in pixels, signed; how many frames it has
; left; and with what strength and speed. And `screen_x`, which is the
; camera plus the shake: it is what the scroll, the HDMA table and OAM see,
; while the tilemap streaming keeps looking at `camera_x`, because the shake is
; a shift of the drawing and not of what has to be loaded.
; The tint is built here during the frame —the map's three palettes, tinted,
; in their CGRAM place— and uploaded by DMA in the next vblank. Before,
; `event_tint` turned the screen off in the middle of the frame to write
; CGRAM directly, and that is a half-tinted frame in the emulator and a black
; band on hardware; the shake gave it away, since it compares frame by frame.
cgram_shadow: .res 512
tint_ready:   .res 1
; And the screen flash: whether there is one built in `pal_buf` to upload,
; where `dma_shadow` uploads from, and the flash itself.
flash_ready: .res 1
shadow_origin:  .res 2
flash_rgb:      .res 3
flash_level: .res 2     ; at scale 256: the high byte is what gets drawn
flash_remain: .res 2    ; frames: a `FlashScreen` may ask for more than 255
flash_tab_r: .res 32    ; the three tables, 32 bytes each
flash_tab_g: .res 32
flash_tab_b: .res 32
flash_tab_level: .res 1
flash_tab_toward: .res 2 ; sixteen-bit: it is added to an index
flash_tab_end: .res 2
; How many poses `vram_drain` can upload this vblank: VQ_PER_FRAME, unless
; the tint has already taken part of the budget.
vq_cap:       .res 1
; The frames since reset, counted by the NMI: the boot waits for them to be
; BOOT_FRAMES, and afterwards it keeps counting for `count_lost`.
boot_frames: .res 1
nmi_seen:         .res 1  ; what it was at the end of the previous pass
lost_frames: .res 1       ; the ones the main loop let go by, saturated

shake_pos:       .res 2
shake_remain:    .res 2
shake_force: .res 1
shake_speed:     .res 1
screen_x:        .res 2
shake_amp: .res 1
shake_sine: .res 1
shake_new: .res 2
shake_cutoff: .res 2
shake_lo:  .res 2
shake_hi:  .res 2
layer_ev:    .res 2
found_layer: .res 1
found_flags: .res 1     ; and the +13 of that page: see `route_for_event`
jump_command:  .res 1  ; the index of the `begin_jump` being built
jump_stuck: .res 1     ; 1 if the jump did not start because the cell is occupied
; What `build_*_jump` gathers while it walks the commands of a jump: how far it
; moves in cells —signed— and which way it ends up facing.
jump_dx:   .res 1
jump_dy:   .res 1
; And the absolute value `jump_direction` compares the two axes with.
facing_abs: .res 2


; 1 while no song is playing. It goes in the BSS and not in the direct page
; —where the rest of the music state lives— because it no longer fits there.
; **Only `music_start_done` puts it at zero**, with interrupts off and next to
; the pointer it speaks of: with it at zero `irq_music` reads the stream
; `music` points at, and a stream that ended left that one past its end. The
; root's `tests/test_music_off.py` guards it.
music_off: .res 1
; Which song RM2k would say it is on, `Game_System`'s `current_music`, in two
; bytes: an index into the three pointer tables with the high one at zero, or
; the high one at $FF for `(OFF)`. **It says the name and not whether anything
; sounds**: a `FadeOutBGM` that reached zero leaves the name there, and a
; battle, an inn, a `MemorizeBGM` or a save after it give that song back, from
; its start. Only what RM2k does with `BgmStop` writes the $FF —`battle_bgm`,
; the end of the inn's, a map that boots silent—, and always after
; `music_off`: `irq_music` reads it as the index while the stream runs. Who
; has to note the song asks `song_named`.
song_current: .res 2
; The jump's offset with the sign already extended to sixteen bits, which is
; how it is added to the cell.
jump_dx16: .res 2
jump_dy16: .res 2
; And what `jump_height_of` takes and returns: the position in pixels of
; whoever jumps, how much the jump has left, and how much the drawing has to
; be raised.
jump_px:   .res 2
jump_py:   .res 2
jump_remain: .res 1
jump_height: .res 2
jump_val:   .res 2
jump_prod: .res 2
jump_sign: .res 2

tint_s:   .res 1
; What the saturation needs while it runs. The three channels go in words and
; not in bytes so `ldx sat_r` can be done directly: the indexes are sixteen
; bits, so an `ldx` on a byte would pick up the next one along with it.
sat_r:    .res 2
sat_g:    .res 2
sat_b:    .res 2
sat_light: .res 1    ; the color's gray, five bits
sat_ch:   .res 1     ; the channel being saturated
sat_upload_mark: .res 1 ; whether oversaturating moves the channel away upward
sat_acc:  .res 3     ; the sum of the three weights, 24 bits
weight_lo: .res 1
weight_hi: .res 1
weight_ch: .res 1

table_r:  .res 32
table_g:  .res 32
table_b:  .res 32
; And the three of the tint alone, which is where the others come from. They go
; in a single array —red at 0, green at 32 and blue at 64— so they can be
; indexed with an offset; the caller says which.
pure:     .res 96

; And a picture's tinted palette is built here before uploading it; the map's
; goes straight to the shadow. You cannot tint in CGRAM by reading it and
; writing it back: a second tint would compound with the first. It always
; starts from the original palette, which is in the ROM. Its last 64 bytes are
; `SAT_NEAR`, in tint_saturated.s, while a palette is tinted.
pal_buf:  .res 512
; The shadow with the screen flash on top —what `flash_range` builds and
; `upload_flash` uploads— lives in this same place: the tinted palette is
; built and copied to the shadow in the same frame, before `flash_tick`
; writes here, and whatever is there is uploaded in the following vblank. Bank
; 0's RAM did not have room for another 512 bytes.

; How many passes X has been held, modulo 256: the autofire phase comes from
; its bit `AUTOFIRE_FRAMES`, see `read_pad`. It is not in the zero page, next
; to `pad_a`, because there were three bytes left there and this costs only
; four more bytes of code in absolute addressing; and absolute is safe because
; `read_pad` already reads `JOY1L` that way, so all its callers have a data
; bank that sees low RAM. It goes at the end so as not to shift anyone's
; address. `boot` sets it to zero even though `read_pad` overwrites it on
; every pass with X released, because with X held since power-on the first
; frame would read garbage in bsnes.
autofire: .res 1

; How many frames some arrow has been held, and which ones were made to repeat
; on this one: see `arrows_repeat`. At the end for the same reason as
; `autofire`.
arrows_frames:     .res 1
arrows_repeated: .res 1
