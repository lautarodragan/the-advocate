; --- the debug screen's switches for the global state -------------------------
;
; The last page of the debug screen —left from its first page— is not the
; game's. Its ranges' window reads `Settings`, `Info` and the actions —see
; "The actions" below—; until 2026-12-20 it was one word, `State`, and the
; list all its rows (taro's).
;
; Under `Settings`, six switches. Three, `Tint`, `Timer` and `Weather`,
; each `[ON]` while the game has its way and `[OFF]` while A forced it off.
; They are for
; bisecting lag and other bugs in a game as it is played: the state the game
; leaves on across maps, which a test's jump clears and a played game keeps.
; taro asked for it on 2026-11-17, after the opening's tint —saturation 40,
; left on through every door— turned out to be the ~35 frames each stone
; lost in the Lazer Teeth HQ, and the timer on screen three more.
;
;   Tint      the screen's `TintScreen`: forced off, the screen is neutral,
;             so the palettes and the flashes take their untinted paths
;   Timer     whether the timer is drawn: forced off, its digits are not
;             —`timer_oam`—; the count runs on, and it still fires its pages
;   Weather   the rain and the sandstorm: forced off, `weather_set` with no
;             weather, so no drops, no grains and no sand overlay
;
; And two the other way round, `[OFF]` until A turns them on, for what only
; debugging wants —taro's, on 2026-12-20—:
;
;   Enemy HP    the battle's target window writes each enemy's HP after
;               its name, which RM2k never shows: `ba_line` in battle.s.
;               The converter's `--enemy-hp` until 2026-12-20
;   Invincible  every attack and every skill against the party's side
;               aimed at a member of the party misses: a physical attack
;               with its hit chance at 0, a skill as one that failed,
;               before its rolls —see battle.s and `ba_skill_one`—. So no
;               damage and no state from them. **Not covered**: the
;               states' slip damage and what the troop's or the map's
;               events take away —`ChangeHP`, a damage floor—, which are
;               the game's, not attacks
;
; And the last says what Select is, taro's, on 2026-12-23:
;
;   Select is Shift   `[ON]`, a page that waits for RM2k's Shift gets it
;                     from Select; `[OFF]`, Select is phasing. It is
;                     `select_shift`, in phasing.s, and not a bit of
;                     `dbg_off`, which has none left. It starts as the
;                     project says, `[pad] debug_select`
;
; Under `Info`, two rows that are not switches but counts, `Range over` and `Time
; over`: the frames the PPU dropped objects on some line, more than 32 on it
; or more than 34 slivers of 8 pixels, since the map was entered or since A
; zeroed the row —see "The PPU's flags" below; taro asked for it on 2026-11-17, after
; the Hover-Tram—.
;
; And under them the build, the map and the hero's cell —below—.
;
; And two actions, which are not rows of the list but go in the ranges'
; window under its words: A on one leaves the screen and does it
; —see "The actions" below—. `Save now` opens the slot screen in save mode,
; whatever the game allows —see "Saving from here"; taro asked for it on
; 2026-12-13, so that a bug report carries a `.srm` from where the game
; forbids saving—, and `Open menu` RM2k's pause menu, whatever the game
; allows —taro asked for it on 2026-12-14, to look at the party, the items
; and the equipment as the engine holds them in games that bring their own
; menu—.
;
; Its rows carry no number, and its entries on the left read `Settings`
; and `Info`, not ranges: on the game's pages the number is the switch's or the variable's
; id, and here it would name only the row's place —taro's, on 2026-12-13—.
;
; **Forcing one off keeps what the game wants**, and gives it back when the
; switch is turned on again: the game's tint, whether its timer shows and its
; weather go to `dbg_kept`, and the live state is the off one. What the
; game asks for while it is forced off goes there too —`dbg_tint_given`,
; `dbg_timer_given` and `dbg_weather_given`, hooks in the three
; commands—, and a save made meanwhile saves the game's, not the forced one
; —`dbg_unforce` and `dbg_force` around the copy, in `save_game`—. So
; turning a switch off and on again changes nothing the game sees. A reset
; —End Game, a Game Over— turns them all on again, and `Enemy HP` and
; `Invincible` off: `dbg_off_boot`; and Select, as it starts.
;
; **What is not here, and why**:
;
;   * The screen's flash and shake: in RM2k 2000 they always end, so they
;     are not state that stays across maps.
;   * The pictures and the panorama: they are what the game shows —Zounds'
;     menus are pictures—, and they cost per frame only while they move.
;   * The counter's digits —`counter.s`—: `enter_map` hides them, so they
;     do not cross a door.
;   * The parallel common events: they are the game's logic, and turning
;     them off changes what happens, not only what it costs.
;
; **What it costs**: the switches, nothing per frame. The forced state is
; the game's own off state, so the main loop does not ask; the three hooks
; run only when a page asks for a tint, a timer or a weather, and each is a
; `jsl` —four bytes— in bank 0. The counts, a read of `STAT77` in the NMI
; and their zeroing on entering a map: fifteen bytes of bank 0 and nine
; cycles a frame, and the NMI's `jsl` only on a frame that went over. The rest lives in `FAR`, `FAR2` and `FAR4`, and only with the debug screen
; —`[debug] debug_screen`—: without it this file assembles nothing.

.if ::DEBUG_SCREEN

; The switches' bits in `dbg_off`, a row each, in the page's order: the
; first `DBG_OFF_FORCED` force the game's state off while set, and the
; rest turn something on while set —`dbg_off_is`—.
DBG_OFF_TINT    = $01
DBG_OFF_TIMER   = $02
DBG_OFF_WEATHER = $04
DBG_OFF_FORCED  = 3
DBG_ON_ENEMY_HP   = $08
DBG_ON_INVINCIBLE = $10
DBG_SELECT_ROW  = 5             ; `Select is Shift`, after the ones with a bit
DBG_OFF_ROWS    = 6
; And not a switch: START asked for the screen and the hero has not stopped
; on a cell yet —`dbg_keys` in debug_screen.s—. Here because `dbg_off_boot`
; already zeroes this byte, and the bank it lives in has no four bytes for
; one more `sta`: every reader of the switches masks its own bit.
DBG_WANT        = $80
; Nor these: A on `Save now` asked for the slot screen and on `Open menu`
; for the pause menu, which `dbg_keys` opens once the screen has closed
; —see "The actions"—. In this byte for the same reason.
DBG_SAVE_NOW    = $40
DBG_MENU_NOW    = $20
; And after them the PPU's two counts, `Range over` and `Time over`:
; `Info`'s rows, as the switches are `Settings`'.
DBG_COUNT_ROWS  = 2
DBG_STATE_ROWS  = DBG_OFF_ROWS + DBG_COUNT_ROWS

.pushseg
.segment "FARBSS"
; Which are forced off. `dbg_off_boot` zeroes it.
dbg_off: .res 1
; The frames the PPU went over its objects on some line since the map was
; entered, or since A zeroed the row: more than 32 objects —range over— and more than 34
; slivers of 8 pixels —time over—. Held at 32767. See "The PPU's flags".
dbg_range_over: .res 2
dbg_time_over:  .res 2
; What the game wants while its switch is off: the tint's four channels
; —`tint_r`, `tint_g`, `tint_b` and `tint_s`—, whether the timer shows, and
; the weather's type and strength.
dbg_kept: .res 7
.popseg
DBG_KEPT_TINT    = dbg_kept + 0
DBG_KEPT_TIMER   = dbg_kept + 4
DBG_KEPT_WEATHER = dbg_kept + 5

; **Split between three banks, and tight**: what the boot and the NMI call
; is in `FAR`, bank 1, entered through the fast mirror; what the commands
; and `save_game` call is in `FAR2`, and what only the screen calls is in
; `FAR4`, next to it —in `FAR3` until 2026-12-09, with the screen—.
; No bank had room for all of it in every game: Sunset over Imdahl's
; `FAR2` is the fullest —measure them with `just space` before adding
; here—.
.pushseg
.segment "FAR"
.a8
.i16

; From `boot_init`: none forced off. Clobbers A.
.proc dbg_off_boot
    lda #0
    sta f:dbg_off
    rtl
.endproc

; From `enter_map_no_events`: the PPU's counts are the map's. Not since the
; boot: the title screen draws with an OAM nobody uploaded —128 objects at
; 0, 0 on snes9x, which never show but are in range— and counted every
; frame of it. Clobbers A.
.proc dbg_counts_zero
    rep #$20
.a16
    lda #0
    sta f:dbg_range_over
    sta f:dbg_time_over
    sep #$20
.a8
    rtl
.endproc

; --- the PPU's flags -------------------------------------------------------------
;
; The console draws at most 32 objects and 34 slivers of 8 pixels on a line,
; and drops the rest; `STAT77` says it happened —bit 6 range over, bit 7 time
; over—. Every character here is a 32x32 object, four slivers, so it is the
; slivers that go first: nine characters on a line. Nothing in the converter
; counts it —taro found the Hover-Tram's crowd, ABL's map 13, cut while
; playing—, and the ports' `tests/objects_per_line.py` counts each map from
; its OAM as it is entered; this is for what that cannot see, a scene that
; brings people in while it plays.
;
; **Read in the NMI, once a frame**: the PPU clears both flags at the end of
; the vblank and sets them while it draws, so at the start of the next
; vblank they hold the whole frame just drawn —the OAM the previous vblank
; uploaded—. Not during a forced blank, says fullsnes: there the console
; keeps the last frame's flags and a load right after a frame that went over
; counts its black frames too; bsnes and snes9x clear them anyway.
;
; **Mesen2 and bsnes's accurate PPU evaluate line 224 too**, whose objects
; would go on line 225, which is not shown; bsnes's fast PPU —the libretro
; core's— and snes9x stop at 223. Every OAM of the runtime hid its unused
; objects at Y 224 until 2026-12-10, and on those two both counts went up
; every frame of every map and screen with nothing
; crowded —taro, in Vampires Dawn—: now they hide where no emulator
; evaluates, see `oam_hide` in far_npcs.s. **A screen that shows no
; objects is counted all the same**: the PPU evaluates OAM whatever `TM`
; says, and a battle keeps the OAM the map uploaded last —crowded only if
; the map was—. This screen does not: `dbg_keys` hides the map's objects
; before opening it, as the pause menu hides them.
;
; From `nmi_boot` with A8 and whatever index width the code it interrupted
; had, so no X; and the NMI saved only A's low byte, so the high one goes to
; the stack here. A has the flags, nonzero.
.proc dbg_over_count
.a8
    php
    rep #$20
.a16
    pha
    and #$0040
    beq range_done
    lda f:dbg_range_over
    inc a
    bmi range_done              ; held at 32767: the screen shows it signed
    sta f:dbg_range_over
range_done:
    lda 1, s
    and #$0080
    beq time_done
    lda f:dbg_time_over
    inc a
    bmi time_done
    sta f:dbg_time_over
time_done:
    pla
    plp
    rtl
.endproc

.popseg

.pushseg
.segment "FAR2"
.a8
.i16

; --- the hooks in the commands ------------------------------------------------

; `op_tint` just wrote the tint: if it is forced off, what was written is the
; game's, and the screen stays neutral. Keeps Y.
.proc dbg_tint_given
    lda f:dbg_off
    lsr a                       ; DBG_OFF_TINT, into the carry
    bcc done
    jsl f:dbg_tint_off
done:
    rtl
.endproc

; `op_timer` starts the timer, with A whether it shows: if the timer is
; forced off, that is the game's, and A comes back 0. Keeps X and Y.
.proc dbg_timer_given
    pha
    lda f:dbg_off
    and #DBG_OFF_TIMER
    beq not_forced
    pla
    sta f:DBG_KEPT_TIMER
    lda #0
    rtl
not_forced:
    pla
    rtl
.endproc

; `op_weather` asks for the weather in `temp` —the type— and `temp + 1` —the
; strength—: if it is forced off, that is the game's, and it asks for none.
; Keeps X and Y.
.proc dbg_weather_given
    lda f:dbg_off
    and #DBG_OFF_WEATHER
    beq done
    lda temp
    sta f:DBG_KEPT_WEATHER
    lda temp + 1
    sta f:DBG_KEPT_WEATHER + 1
    stz temp
    stz temp + 1
done:
    rtl
.endproc

; --- forcing off and giving back the tint and the timer -------------------------

; The tint to `dbg_kept`, and the screen neutral. `tint_r`, `tint_g` and
; `tint_b` are three bytes in a row of the direct page. Keeps Y.
.proc dbg_tint_off
    phx
    ldx #2
each:
    lda tint_r, x
    sta f:DBG_KEPT_TINT, x
    lda #TINT_NEUTRAL
    sta tint_r, x
    dex
    bpl each
    lda f:tint_s
    sta f:DBG_KEPT_TINT + 3
    lda #TINT_NEUTRAL
    sta f:tint_s
    plx
    rtl
.endproc
.assert tint_g = tint_r + 1 && tint_b = tint_r + 2, error, "dbg_tint_off takes tint_r, tint_g and tint_b as three bytes in a row"

; And back from `dbg_kept`. Clobbers X.
.proc dbg_tint_back
    ldx #2
each:
    lda f:DBG_KEPT_TINT, x
    sta tint_r, x
    dex
    bpl each
    lda f:DBG_KEPT_TINT + 3
    sta f:tint_s
    rtl
.endproc

; Whether the timer shows, to `dbg_kept`, and hidden.
.proc dbg_timer_off
    lda f:timer_visible
    sta f:DBG_KEPT_TIMER
    lda #0
    sta f:timer_visible
    rtl
.endproc

; And back: only if it still runs. A timer that stopped meanwhile —its end,
; or a `StopTimer`— hides as RM2k hides it, and no hook had to see that: a
; timer that does not run never shows —see `timer_tick` and `op_timer`—.
.proc dbg_timer_back
    lda f:timer_active
    beq hidden
    lda f:DBG_KEPT_TIMER
hidden:
    sta f:timer_visible
    rtl
.endproc

; --- the save ------------------------------------------------------------------

; Around `save_game`'s copy: what is forced off goes back to the game's for
; the copy —`dbg_unforce`— and off again after it —`dbg_force`—. Of the
; weather only the type and the strength, which is what is saved: no frame
; goes by in between to see them without their drops. Clobbers A and X.
.proc dbg_unforce
    lda f:dbg_off
    lsr a                       ; DBG_OFF_TINT
    bcc tint_done
    jsl f:dbg_tint_back
tint_done:
    lda f:dbg_off
    and #DBG_OFF_TIMER
    beq timer_done
    jsl f:dbg_timer_back
timer_done:
    lda f:dbg_off
    and #DBG_OFF_WEATHER
    beq done
    lda f:DBG_KEPT_WEATHER
    sta f:WEATHER_L
    lda f:DBG_KEPT_WEATHER + 1
    sta f:WEATHER_L + 1
done:
    rtl
.endproc

.proc dbg_force
    lda f:dbg_off
    lsr a                       ; DBG_OFF_TINT
    bcc tint_done
    jsl f:dbg_tint_off
tint_done:
    lda f:dbg_off
    and #DBG_OFF_TIMER
    beq timer_done
    jsl f:dbg_timer_off
timer_done:
    lda f:dbg_off
    and #DBG_OFF_WEATHER
    beq done
    lda #0
    sta f:WEATHER_L
    sta f:WEATHER_L + 1
done:
    rtl
.endproc
.assert DBG_OFF_TINT = 1, error, "the hooks find the tint's switch with an lsr"

.popseg

; --- the page, next to the screen ----------------------------------------------

.pushseg
.segment "FAR4"
.a8
.i16

; Row A of the page, forced off if it was not and given back if it was. The
; map takes it when the screen closes: `back_to_map` applies the tint
; and its palettes, the timer's included, and the objects are built again.
; On a count, zeroed.
.proc dbg_off_flip
    cmp #DBG_OFF_ROWS
    bcc a_switch
    ; A count: zeroed, to count again from here.
    jsr dbg_count_at
.a16
    lda #0
    sta f:dbg_range_over, x
    sep #$20
.a8
    rts
a_switch:
    cmp #DBG_SELECT_ROW
    bne with_a_bit
    lda f:select_shift
    eor #PAD_SELECT
    sta f:select_shift
.if ::DEBUG_PHASING
    lda #0                      ; whoever was walking through walls no longer
    sta f:phasing               ; has the key that stops it: see phasing.s
.endif
    rts
with_a_bit:
    rep #$20
.a16
    and #$00FF
    tax
    sep #$20
.a8
    lda f:dbg_off_bits, x
    sta temp
    lda f:dbg_off
    eor temp
    sta f:dbg_off
    cpx #DBG_OFF_FORCED
    bcs done                    ; `Enemy HP` or `Invincible`: only its bit
    and temp
    beq back                    ; it was off, and goes back
    cpx #1
    bcc tint_now_off
    beq timer_now_off
    ; The weather to `dbg_kept`, and none.
    lda f:WEATHER_L
    sta f:DBG_KEPT_WEATHER
    lda f:WEATHER_L + 1
    sta f:DBG_KEPT_WEATHER + 1
    stz temp
    stz temp + 1
    bra weather_now
tint_now_off:
    jsl f:dbg_tint_off
    rts
timer_now_off:
    jsl f:dbg_timer_off
    rts
back:
    cpx #1
    bcc tint_now_back
    beq timer_now_back
    ; And back: `weather_set` starts it again, its drops off and its
    ; randomness at its seed, as a `WeatherEffects` that changes it does.
    lda f:DBG_KEPT_WEATHER
    sta temp
    lda f:DBG_KEPT_WEATHER + 1
    sta temp + 1
weather_now:
    CALL0 weather_set
    rts
tint_now_back:
    jsl f:dbg_tint_back
    rts
timer_now_back:
    jsl f:dbg_timer_back
done:
    rts
.endproc

; --- the actions ----------------------------------------------------------------
;
; **Under `Settings` and `Info`, in the ranges' window, go the actions**: A
; on one leaves the screen as B does and leaves its request in `dbg_off`,
; and `dbg_keys` serves it once the screen has closed. On them the list
; shows `Info`'s rows. They were rows of the list until 2026-12-14,
; when `Open menu` came and the page, ten rows with the build's, the
; map's and the hero's, had none left: taro's choice, see
; `the-debug-screen-opens-the-pause-menu` in the tasks.
;
;   Save now    the slot screen in save mode, before the map comes back:
;               see "Saving from here"
;   Open menu   RM2k's pause menu, after the map comes back, as B opens
;               it: `menu_screen` from `dbg_keys`. **Without looking at
;               `ChangeMainMenuAccess`** —the forbidden bit of `FAR_ACCESS`
;               stays as the game left it— nor at whether a page is
;               running, which RM2k's B waits for, so it opens in a game
;               that closes the menu, or reads B for its own, as The Way
;               does. The menu is in every cartridge —`menu.s` is the
;               runtime's, whatever the game does with it—, so this costs
;               only the request and its call. What a moment the game never
;               allows leaves —an item used, a member's equipment changed
;               while a page runs— is the user's risk, and no guard is
;               spent on it (taro's). It is easyrpg's debug scene's `Open
;               Menu` —`DoOpenMenu`, `Scene_Menu` in its place, with no map
;               in between—, which RPG_RT 2000's F9 does not have.
;
; From the ranges' A, with A the range: `DBG_STATE_LABELS` on.
.proc dbg_action
.a8
.i16
    rep #$20
.a16
    and #$00FF
    tax
    sep #$20
.a8
    lda f:dbg_off
    ora f:dbg_action_bits - DBG_STATE_LABELS, x
    sta f:dbg_off
    rts
.endproc

; `Open menu`, if A on it asked: the pause menu, over the map that came
; back, as B opens it. From `dbg_keys`, the last it does —its branches reach
; no further—. Clobbers everything.
.proc dbg_menu
.a8
.i16
    lda f:dbg_off
    bit #DBG_MENU_NOW
    beq done
    eor #DBG_MENU_NOW
    sta f:dbg_off
    jsl f:menu_screen
done:
    rts
.endproc

; --- saving from here --------------------------------------------------------
;
; `Save now`: the slot screen in save mode, as `OpenSaveMenu` opens it, from
; wherever the screen opened —taro's, on 2026-12-13—. Opened from here and
; not by the game's menu, so it works in a game that brings its own menu,
; and **without looking at `ChangeSaveAccess`**: the forbidden bit of
; `FAR_ACCESS` stays as the game left it, and goes into the save as the
; game's. A on the row leaves the screen as B does and leaves the request,
; `DBG_SAVE_NOW` —see "The actions"—; `dbg_keys` serves it once the screen is closed, with the
; map's mode back, before the map comes back —`big_back_far`—, as
; `op_save` brings it back after `save_menu`.
;
; **A page halfway through running is saved with the game**, as
; `OpenSaveMenu` saves its own: `save_menu` with Y on `ev_cur`, the command
; the foreground goes on with on its next tick, and loading it goes on
; from there —see `fg_resume` in save_game.s—. The screen opens with no box
; up, so the page is between two commands or in a `Wait`, whose frames
; left are not saved: the load goes on with the command after it. With no
; page, `save_menu` from after its copy, so the save says "none" as the
; pause menu's does. It is easyrpg's debug scene's `Save` —RPG_RT 2000's F9
; has none—: `Scene_Debug` goes back to the map and pushes `Scene_Save`,
; which saves the map's interpreter with the rest. What a save taken at a
; moment the game would never allow leaves is the user's risk, and no guard
; is spent on it (taro's).
;
; From `dbg_keys`, with `pair_ev` at $FF: the main loop's, outside the
; parallels. Clobbers everything.
.proc dbg_save
.a8
.i16
    lda f:dbg_off
    and #<~DBG_SAVE_NOW
    sta f:dbg_off
    lda ev_active
    beq no_page
    ldy ev_cur
    jsl f:save_menu             ; in save_game.s
    rts
no_page:
    jsl f:save_menu::the_screen
    rts
.endproc

; For row A of the counts, past the switches: X its count's offset from
; `dbg_range_over`, with A16. Takes the carry set.
.proc dbg_count_at
.a8
    sbc #DBG_OFF_ROWS
    asl a
    rep #$20
.a16
    and #$00FF
    tax
    rts
.endproc
.assert dbg_time_over = dbg_range_over + 2, error, "dbg_count_at takes the two counts as two words in a row"

; Carry set if row A shows `[OFF]`: one of the first `DBG_OFF_FORCED` with
; its bit, forced off, or one of the rest without it. Clobbers A and X.
.proc dbg_off_is
.a8
.i16
    cmp #DBG_SELECT_ROW
    bne with_a_bit
    lda f:select_shift
    eor #PAD_SELECT
    bra forced                  ; off without its bit
with_a_bit:
    rep #$20
.a16
    and #$00FF
    tax
    sep #$20
.a8
    lda f:dbg_off_bits, x
    and f:dbg_off
    cpx #DBG_OFF_FORCED
    bcc forced
    eor f:dbg_off_bits, x       ; one that turns on: off without its bit
forced:
    cmp #1                      ; a bit at all: carry set
    rts
.endproc

; --- the map the hero is on -------------------------------------------------
;
; Under the state's rows, on the list's last but one, out of the cursor's
; reach: `Map 0054: Outfitter`, the map's RM2k id —`map_rm2k`, as the events
; see it— and its name in the map tree. taro asked for it on 2026-12-09. The
; names travel in the `.msu` with the screen's other data, a piece
; `dbg_maps` with a record per map of the cartridge: its name, already in
; the screen's letters and cut where the row ends, and the letter-phases
; its row composes that the state's block does not have —see `maps` in
; rm2k-snes-screens' debug_screen.rs—. The ROM keeps the piece's unit, the
; label and this code.

; And under it, on the list's last row, **the cell the hero is on**: `Hero
; at (46, 15)`, `tile_x` and `tile_y`, which are RM2k's own —numbered from 0
; as the editor numbers them, the ones `ControlVars` reads—, so a bug report
; names the cell as it names an event's. taro asked for it on 2026-12-13.
; The screen opens with the hero on a cell —`dbg_keys` waits for the step to
; end—. The label is in the state's block —`HERO_LABEL` in
; rm2k-snes-screens' debug_screen.rs—; the numbers' letters, which move with
; the cell, go through the cache's ring, a seek each the cache lacks, as a
; variable's value does: at most eight, the six digits, the comma and the
; parenthesis. Not in the block, because a digit is nine of the 512's pixels
; wide and so lands at every phase: ten digits at eight phases in the block,
; to spare a few seeks on one page.

DBG_HERO_ROW = DBG_ROW0 + 2 * (DBG_ROWS - 1)
DBG_MAP_ROW = DBG_HERO_ROW - 2
.assert DBG_COUNT_ROWS < DBG_ROWS - 2, error, "the map's row is not below Info's"

; The map's record: its name into `DBG_MAP_NAME`, and its block into the
; cache from `DBG_B0`, which the state's goes after. If the `.msu` does
; not answer in time, no name: the row says the id. From `block_load`,
; A16; returns with A8.
.proc dbg_map_load
.a16
.i16
    lda #0
    sta f:DBG_MAP_NAME          ; no name until it is read
    lda #4
    sta f:DBG_RD_LEN
    ldy #.loword(DBG_MAP_AT)
    lda map_current
    asl a
    asl a                       ; a unit and a byte per map
    ldx #.loword(dbg_maps)
    jsr dbg_read
.a8
    bcs none
    rep #$20
.a16
    lda #DBG_MAP_NAME_BYTES
    sta f:DBG_RD_LEN
    lda f:DBG_MAP_AT
    clc
    adc #.loword(dbg_maps)
    tax
    lda f:DBG_MAP_AT + 2
    ldy #.loword(DBG_MAP_NAME)
    jsr dbg_read
.a8
    bcs none
    rep #$20
.a16
    ; Its block goes on right after the name.
    lda #2
    sta f:DBG_RD_LEN
    ldy #.loword(DBG_BN)
    jsr dbg_more
    rep #$20
.a16
    jmp block_take
none:
    rts
.endproc

; Above the map's row, **which build the ROM is**, `Build 8efe 7300 / 5dab b80b`
; —the tools' commit and the game's, see build_id.s—, and under it, only
; when a save was loaded and another build wrote it, that one's: `Save` and
; its id. taro asked for it on 2026-12-11. The ROM's letters that the
; state's block lacks are in a block of their own, `dbg_id_block`, last in
; the `.msu` —the emission writes it, it is the one that knows the id:
; `row_block` in rm2k-snes-screens—, which `block_load` reads after the
; state's; a save's can be any, and go through the cache's ring.
; How each half is written, at `id_letters`.
DBG_BUILD_ROW = DBG_MAP_ROW - 4
DBG_SAVE_ROW  = DBG_MAP_ROW - 2
.assert DBG_ROW0 + 2 * DBG_COUNT_ROWS <= DBG_BUILD_ROW, error, "the build's rows are not below Info's"
.assert DBG_OFF_ROWS <= DBG_ROWS, error, "Settings has more rows than the list"

; From `compose`, A8; clobbers A, X and Y.
; The id at `source` as `BuildId::shown` writes it, in mapdata's
; build_id.rs —the emission puts this row's letter-phases in the id's
; block from that, so the two have to agree—: each half that is a commit,
; eight hex digits in git's lower case, in two groups of four (taro's,
; 2026-12-11), and `BUILD_SEPARATOR` between the halves. The padding is
; not written. Clobbers X, Y and `DBG_T1`.
.macro id_letters source
    half_letters source, 0
    jsr separator
    half_letters source, BUILD_HALF
.endmacro

; One half of the id at `source`, from its byte `first`. `DBG_T1` says
; whether it is a commit, for the gap after the fourth letter.
.macro half_letters source, first
.local check, digit, not_hex, keep, each, no_gap, blank
    ldx #first
    ldy #BUILD_COMMIT
check:
    lda f:source, x
    cmp #'0'
    bcc not_hex
    cmp #'9' + 1
    bcc digit
    cmp #'a'
    bcc not_hex
    cmp #'f' + 1
    bcs not_hex
digit:
    inx
    dey
    bne check
    lda #1
    bra keep
not_hex:
    lda #0
keep:
    sta f:DBG_T1
    ldx #first
each:
    cpx #first + BUILD_COMMIT / 2
    bne no_gap
    lda f:DBG_T1
    beq no_gap
    lda #' '
    jsr letter
no_gap:
    lda f:source, x
    cmp #' '
    beq blank
    jsr letter
blank:
    inx
    cpx #first + BUILD_HALF
    bcc each
.endmacro

.proc dbg_build_rows
.a8
.i16
    lda #DBG_WHITE
    sta temp + 1
    lda #DBG_BUILD_ROW
    ldy #DBG_NUMBER_COL
    jsr at
    ldx #0
label:
    lda f:dbg_build_label, x
    jsr letter
    inx
    cpx #.strlen(DBG_BUILD_LABEL)
    bcc label
    id_letters BUILD_ROM_ID
    ; The save's, if one was loaded —its first byte is not zero— and it is
    ; not this build's.
    lda f:BUILD_RAM_SAVE
    beq done
    ldx #0
same:
    lda f:BUILD_RAM_SAVE, x
    cmp f:BUILD_ROM_ID, x
    bne other
    inx
    cpx #BUILD_ID_BYTES
    bcc same
done:
    rts
other:
    lda #DBG_SAVE_ROW
    ldy #DBG_NUMBER_COL
    jsr at
    ldx #0
save_label:
    lda f:dbg_save_label, x
    jsr letter
    inx
    cpx #.strlen(DBG_SAVE_LABEL)
    bcc save_label
    id_letters BUILD_RAM_SAVE
    rts

separator:
    ldx #0
:   lda f:dbg_build_separator, x
    jsr letter
    inx
    cpx #.strlen(BUILD_SEPARATOR)
    bcc :-
    rts
.endproc

dbg_build_label: .byte DBG_BUILD_LABEL
dbg_save_label: .byte DBG_SAVE_LABEL
dbg_build_separator: .byte BUILD_SEPARATOR

; The map's row: the label, the id and the name `dbg_map_load` read; and
; under it the hero's cell. The last of `compose`, A8.
.proc dbg_map_row
.a8
.i16
    lda #DBG_WHITE
    sta temp + 1
    lda #DBG_MAP_ROW
    ldy #DBG_NUMBER_COL
    jsr at
    ldx #0
label:
    lda f:dbg_map_label, x
    jsr letter
    inx
    cpx #.strlen(DBG_MAP_LABEL)
    bcc label
    rep #$20
.a16
    lda map_current
    asl a
    tax
    lda f:map_rm2k, x
    jsr four_digits
.a8
    lda #':'
    jsr letter
    lda #' '
    jsr letter
    ldx #0
name:
    txa
    cmp f:DBG_MAP_NAME          ; its length
    bcs done
    lda f:DBG_MAP_NAME + 1, x
    jsr letter
    inx
    bra name
done:
    lda #DBG_HERO_ROW
    ldy #DBG_NUMBER_COL
    jsr at
    ldx #0
hero_label:
    lda f:dbg_hero_label, x
    jsr letter
    inx
    cpx #.strlen(DBG_HERO_LABEL)
    bcc hero_label
    rep #$20
.a16
    lda tile_x
    jsr cell
.a8
    lda #','
    jsr letter
    lda #' '
    jsr letter
    rep #$20
.a16
    lda tile_y
    jsr cell
.a8
    lda #')'
    jmp letter

; A16, a cell's coordinate, 0 to 999 —RM2k's maps are at most 500 by 500—,
; in as many digits as it takes, as the editor writes it: `four_digits`'
; places from the first one that is not a zero in front. Returns with A8.
.a16
cell:
    sta f:DBG_T1
    cmp #10
    bcc ones
    cmp #100
    bcc tens
    ldy #100
    jsr four_digits::digit
tens:
    ldy #10
    jsr four_digits::digit
ones:
    ldy #1
    jsr four_digits::digit
    sep #$20
.a8
    rts
.endproc
.assert DBG_MAP_NAME_BYTES < 256, error, "dbg_map_row counts a map's name in a byte"

dbg_map_label: .byte DBG_MAP_LABEL
dbg_hero_label: .byte DBG_HERO_LABEL

; Row A's name, a length and its letters: X its offset in `dbg_off_names`.
; Clobbers A.
.proc dbg_off_name
    rep #$20
.a16
    and #$00FF
    tax
    sep #$20
.a8
    lda f:dbg_off_name_at, x
    rep #$20
.a16
    and #$00FF
    tax
    sep #$20
.a8
    rts
.endproc

.popseg

; The page's tables, read with long addresses, in `FAR4` with the code
; that reads them. In bank 1 from 2026-11-17 until 2026-12-13, when
; `FAR3`, where that code was until 2026-12-09, was Zounds' fullest bank;
; bank 1 is every game's, and the test game's `lint` had one byte left
; there when `Save now` asked for its name.
.pushseg
.segment "FAR4"
dbg_off_bits:
    .byte DBG_OFF_TINT, DBG_OFF_TIMER, DBG_OFF_WEATHER
    .byte DBG_ON_ENEMY_HP, DBG_ON_INVINCIBLE
.assert * - dbg_off_bits = DBG_SELECT_ROW, error, "a switch of the state without its bit"
; The names, in the screen's letters: an ASCII letter is its own byte —see
; `Glyphs::encode` in rm2k-snes-screens—, and the console's glyphs are
; always there.
; The names are the converter's —`STATE_SWITCHES`, `STATE_COUNTS` and
; `STATE_ACTIONS` in rm2k-snes-screens' debug_screen.rs—, which writes the
; letters they compose into the page's block in the `.msu`: see
; `block_load`.
.assert DBG_STATE_SWITCHES = DBG_OFF_ROWS && DBG_STATE_COUNTS = DBG_COUNT_ROWS && DBG_STATE_NAMES = DBG_STATE_ROWS, error, "the state's page's rows are not the converter's names"
; And after the rows' names, the ranges' window's: `Settings`, `Info` and
; the actions, `STATE_LABELS` and `STATE_ACTIONS` there —`compose` writes
; them as range `DBG_STATE_ROWS` on—.
dbg_off_names:
dbg_off_name_tint:    .byte .strlen(DBG_STATE_NAME_0), DBG_STATE_NAME_0
dbg_off_name_timer:   .byte .strlen(DBG_STATE_NAME_1), DBG_STATE_NAME_1
dbg_off_name_weather: .byte .strlen(DBG_STATE_NAME_2), DBG_STATE_NAME_2
dbg_off_name_enemy:   .byte .strlen(DBG_STATE_NAME_3), DBG_STATE_NAME_3
dbg_off_name_invin:   .byte .strlen(DBG_STATE_NAME_4), DBG_STATE_NAME_4
dbg_off_name_select:  .byte .strlen(DBG_STATE_NAME_5), DBG_STATE_NAME_5
dbg_off_name_range:   .byte .strlen(DBG_STATE_NAME_6), DBG_STATE_NAME_6
dbg_off_name_time:    .byte .strlen(DBG_STATE_NAME_7), DBG_STATE_NAME_7
dbg_off_name_set:     .byte .strlen(DBG_STATE_LABEL_0), DBG_STATE_LABEL_0
dbg_off_name_info:    .byte .strlen(DBG_STATE_LABEL_1), DBG_STATE_LABEL_1
dbg_off_name_save:    .byte .strlen(DBG_ACTION_NAME_0), DBG_ACTION_NAME_0
dbg_off_name_menu:    .byte .strlen(DBG_ACTION_NAME_1), DBG_ACTION_NAME_1
dbg_off_name_at:
    .byte dbg_off_name_tint - dbg_off_names, dbg_off_name_timer - dbg_off_names
    .byte dbg_off_name_weather - dbg_off_names
    .byte dbg_off_name_enemy - dbg_off_names, dbg_off_name_invin - dbg_off_names
    .byte dbg_off_name_select - dbg_off_names
    .byte dbg_off_name_range - dbg_off_names, dbg_off_name_time - dbg_off_names
.assert * - dbg_off_name_at = DBG_STATE_ROWS, error, "a row of the state's page without its name"
    .byte dbg_off_name_set - dbg_off_names, dbg_off_name_info - dbg_off_names
.assert * - dbg_off_name_at = DBG_STATE_ROWS + DBG_STATE_LABELS, error, "a word of the state's page without its name"
    .byte dbg_off_name_save - dbg_off_names, dbg_off_name_menu - dbg_off_names
.assert * - dbg_off_name_at = DBG_STATE_ROWS + DBG_STATE_LABELS + DBG_STATE_ACTIONS, error, "an action of the state's page without its name"
; Each action's request, in its order: see "The actions".
dbg_action_bits:
    .byte DBG_SAVE_NOW, DBG_MENU_NOW
.assert * - dbg_action_bits = DBG_STATE_ACTIONS, error, "an action of the state's page without its request"

.popseg
.endif
