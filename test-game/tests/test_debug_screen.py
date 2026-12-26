"""The debug screen: RPG_RT's F9, which START opens from the map, against
its goldens and against RAM.

It is a feature of the tools for any game, behind `[debug] debug_screen`
—`debug_screen.s` in the runtime, `debug_screen.rs` in
`rm2k-snes-screens`—, and a port turns it on while it is being debugged:
here it is the `debug` cartridge's `--debug-screen`, which starts at the
outfitter's, map 54. What RPG_RT 2000 does, measured under Wine, is in
`tasks/a-debug-screen-in-the-pause-menu.md` of the-advocate-work; it was
the pause menu's last row until 2026-12-11, and START its own since,
whatever the game does with the menu —
`tasks/the-debug-screen-cannot-be-opened-where-the-menu-is-closed.md`—.

* **A switch**: Wren, left of where the cartridge starts, has a second
  page on switch 1851, which draws nobody. The screen turns 1851 on, and
  when the screen closes the map's refresh picks that page: she is
  gone. That is RPG_RT's `need_refresh`.
* **A variable**: 2346, the weathercock's Gusts, goes up by one with
  right, by ten with R and down by one with left.
* **The state's switches**, the screen's last page: the tint, the timer
  and the weather forced off and given back —`runtime/debug_switches.s`—.
  The weathercock, right of the start, leaves all three: a dusk tint, a
  minute and a half on the timer, shown, and the weakest rain.
* **The PPU's counts**, under them: the frames the console dropped objects
  on a line, counted on the observatory, map 53, whose ten stargazers in a
  row are more slivers than the PPU fetches, against what its OAM predicts,
  shown in the page and zeroed with A.
* **Saving from it**: the state's page's `Save now`, where the hourglass,
  below the start, has forbidden saving, and halfway through its page.
* **The pause menu from it**: the state's page's `Open menu`, at the camp
  whose night watch closed the menu, and halfway through the hourglass's
  page, where RM2k's B never opens it.

**All in hardware frames**: with the screen open `ticks` does not advance.
The pauses are long on purpose: after a range step the list's text takes
some twenty-five frames to show whole —ten rows typeset—, and after a page
flip some thirty-five: see `test_a_step_shows_whole_in_what_it_measured`.

**With the MSU-1**: the screen's font, names and windows travel only in
the `.msu` —see "What comes from the `.msu`" in the runtime's
debug_screen.s—, so these sessions find it next to the ROM, and without
it, or with another build's, START does not open the screen:
`test_without_the_msu_1_start_does_not_open_it`. What the screen read
from the port is compared with the `.msu`'s bytes on the walk over every
range, `test_no_range_runs_out_of_quads`.

A Blurred Line's `test_debug_screen_golden.py`, in the ports, until
2026-11-30, where the `party-11` page and the harness put the hero on its
map 278, and the tint, the timer, the rain were written in RAM; its walk
over ABL's own names stays there.
"""

import functools
import json
import os
import shutil

import pytest

from rm2k_snes_harness import ACCURATE, AUDIT, SNES9X, Session, golden, require, retro

import ppu_objects
from play import (TITLE_HEADROOM, boot, choose, close_the_boxes, forget_saves,
                  save_through_the_menu, step as walk, tap, talk,
                  walk_and_talk)

CARTRIDGE = "debug"
# With the debugging aids over the meadow and the arena, and its pieces past
# 16 MB of the `.msu`: see `advocate.toml`.
LINT = "lint-debug"
OUTFITTER, OBSERVATORY = 54, 53
THE_SWITCH = 1851
THE_VARIABLE = 2346
# Below the weathercock's cell and right of it: the gate to the
# observatory, from the start.
TO_THE_GATE = (("down", 3), ("right", 4))

# The pause menu, on B, and the frames it takes to draw.
OPEN_MENU = (52, ("b:40",))
SETTLE = 60


def in_the_wram(address):
    return address & 0x1FFFF


def run_hardware(console, frames, presses=()):
    """`frames` hardware frames, each `BUTTON:FRAME` of `presses` held on
    that frame alone: A Blurred Line's `run_hardware`."""
    when = {}
    for press in presses:
        button, _, frame = press.partition(":")
        when.setdefault(int(frame), []).append(button)
    for n in range(frames):
        console.hold(*when.get(n, ()))
        console.run(1)
    console.hold()
    return console


def step(console, *taps):
    """Each tap alone, with the text let settle after it."""
    for tap in taps:
        run_hardware(console, SETTLE, (tap + ":2",))


def byte(s, name):
    return s.console.ram(in_the_wram(s.symbol(name)), 1)[0]


def on_the_map(msu=True, rom=None, core=SNES9X, options=None):
    """The cartridge at the outfitter's, with the MSU-1 and the build's
    `.msu` —or the ROM at `rom`, with whatever `.msu` is next to it—."""
    require(core)
    s = Session(core, on=CARTRIDGE, msu=msu, rom=rom, options=options)
    assert "debug_screen" in s.cartridge.symbols, (
        "the debug cartridge has no debug screen: --debug-screen")
    s.until("control at the outfitter's",
            lambda: s.map_() == OUTFITTER and s.has_control(), 600)
    s.run(40)
    return s


def to_page(s, page):
    """Right or left, the shorter way round, until the screen is on page
    `page` of its ranges —the state's is `DBG_PAGES`—."""
    pages = s.symbol("DBG_PAGES") + 1
    now = byte(s, "DBG_PAGE")
    button = "right" if (page - now) % pages <= (now - page) % pages else "left"
    for _ in range(pages):
        if byte(s, "DBG_PAGE") == page:
            return
        step(s.console, button)
    raise AssertionError("the screen did not reach page %d" % page)


def to_range(s, k):
    for _ in range(s.symbol("DBG_RANGES") + 1):
        if byte(s, "DBG_RANGE") == k:
            return
        step(s.console, "down")
    raise AssertionError("the screen did not reach range %d" % k)


def switch_pages(s):
    return -(-s.symbol("DBG_SWITCHES") // 100)


def test_a_switch_turned_on_there_changes_the_page_on_the_map():
    s = on_the_map()
    c = s.console
    assert not s.switch(THE_SWITCH)
    golden("debug-screen-map-before", c.image(), SNES9X)
    step(c, "start")
    golden("debug-screen-opened", c.image(), SNES9X)
    # The switches' page of 1801 to 1900, its sixth range, and A: the list
    # on 1851, its first row.
    to_page(s, (THE_SWITCH - 1) // 100)
    to_range(s, (THE_SWITCH - 1) % 100 // 10)
    step(c, "a")
    golden("debug-screen-range-1851", c.image(), SNES9X)
    step(c, "a")
    assert s.switch(THE_SWITCH), "A on 1851 did not turn it on"
    golden("debug-screen-1851-on", c.image(), SNES9X)
    # B to the ranges, B to the map: Wren is gone.
    step(c, "b")
    run_hardware(c, 90, ("b:2",))
    assert not s.byte("menu_open")
    golden("debug-screen-map-after", c.image(), SNES9X)
    assert s.switch(THE_SWITCH)


# Common event 500, the Poster, automatic: it shows a big picture, waits a
# second, erases it and turns its switch off. Nothing in the game turns it on.
THE_POSTER = 2680


def test_a_common_event_only_it_can_start_shows_nothing(core):
    """The screen writes any switch, the ones nothing in the game turns on
    too. The big pictures of a common event that waits for one of those are
    not in the cartridge —`common_bigs` in rm2k-snes-convert's
    `convert.rs`—, so the Poster, started from here, runs to its end, its
    wait included, over a map that does not change: its `ShowPicture` names
    no other picture. Seen red with the cartridge carrying it: it covered
    the map."""
    s = on_the_map(core=core)
    c = s.console
    step(c, "start")
    to_page(s, (THE_POSTER - 1) // 100)
    to_range(s, (THE_POSTER - 1) % 100 // 10)
    step(c, "a", *["down"] * ((THE_POSTER - 1) % 10), "a")
    assert s.switch(THE_POSTER), "A on 2680 did not turn it on"
    step(c, "b")
    c.hold("b")
    c.run(2)
    c.hold()
    s.until("back on the map", lambda: not s.byte("menu_open"), 60)
    ticks = 0
    while s.switch(THE_POSTER):
        assert not s.byte("BIG_FLAGS") & s.symbol("BIG_ON"), "a picture came up"
        s.advance()
        ticks += 1
        assert ticks < 300, "the Poster never ended"
    assert ticks > 40, "the Poster did not wait: %d ticks" % ticks
    assert s.has_control()


# The camp, map 33, where the night watch asks what is off-limits tonight:
# below its landing, and his second option, the menu. See
# `test_pause_menu.py`.
CAMP = 33
BELOW_THE_LANDING = (11, 9)
THE_MENU = 1
NO_MENU = 0x02


def test_start_opens_it_where_the_menu_is_closed(core):
    """taro, 2026-12-11, on The Way, which closes the pause menu and reads
    B for a menu of its own: there was no way into the screen. So START is
    the screen's, from the map, whatever the game did with the menu, and the
    pause menu stays on B —`dbg_keys` in the runtime's debug_screen.s, and
    `the-debug-screen-cannot-be-opened-where-the-menu-is-closed` in the
    tasks—. B opens the pause menu at the outfitter's, where it is allowed;
    at the camp the night watch closes it, B no longer opens it, and START
    opens the screen, as on any map; B leaves it, and the camp is back with
    the menu still closed."""
    s = on_the_map(core=core)
    c = s.console
    run_hardware(c, *OPEN_MENU)
    assert s.byte("menu_open"), "B did not open the pause menu"
    run_hardware(c, 60, ("b:2",))
    assert not s.byte("menu_open"), "B did not close the pause menu"
    s.go_to_map(CAMP, *BELOW_THE_LANDING)
    s.until("control at the camp",
            lambda: s.map_() == CAMP and s.has_control(), 600)
    talk(s, "right")
    s.until("the night watch's box", s.box_up, 300)
    s.press("a")
    choose(s, THE_MENU)
    s.until_control()
    access = c.ram(in_the_wram(s.symbol("far_access")), 1)[0]
    assert access & NO_MENU, "the night watch did not close the menu"
    run_hardware(c, 60, ("b:2",))
    assert not s.byte("menu_open"), "B opened the pause menu while closed"
    cell = s.cell()
    run_hardware(c, 60, ("start:2",))
    assert s.byte("menu_open"), "START did not open the debug screen"
    golden("debug-screen-opened", c.image(), core)
    run_hardware(c, 90, ("b:2",))
    assert not s.byte("menu_open"), "B did not leave the debug screen"
    assert s.map_() == CAMP and s.cell() == cell and s.has_control()
    golden("debug-screen-start-back-at-the-camp", c.image(), core)
    access = c.ram(in_the_wram(s.symbol("far_access")), 1)[0]
    assert access & NO_MENU, "the screen opened the menu for the game"


def test_start_halfway_through_a_step_waits_for_the_cell(core):
    """START while the hero walks: the screen opens on the first frame he
    stands on a cell, as the pause menu waits for the step to end, and the
    map comes back with him there —`dbg_keys` in the runtime's
    debug_screen.s—. Down from the outfitter's start, START pressed
    halfway through the first step and the arrow held on."""
    s = on_the_map(core=core)
    c = s.console
    start = s.cell()
    c.hold("down")
    for _ in range(30):
        c.run(1)
        if s.byte("step_left"):
            break
    else:
        raise AssertionError("the hero did not start a step down")
    c.hold("down", "start")
    c.run(2)
    assert s.byte("step_left") and not s.byte("menu_open"), (
        "the screen opened halfway through the step")
    for _ in range(30):
        c.hold("down")
        c.run(1)
        if s.byte("menu_open"):
            break
    else:
        raise AssertionError("START while walking never opened the screen")
    assert s.word("hero_y") % 16 == 0 and not s.byte("step_left"), (
        "the screen opened with the hero off a cell: y %d" % s.word("hero_y"))
    opened_at = s.cell()
    assert opened_at[1] > start[1], "the hero never left %s" % (start,)
    run_hardware(c, SETTLE)
    run_hardware(c, 90, ("b:2",))
    assert not s.byte("menu_open"), "B did not leave the debug screen"
    assert s.cell() == opened_at and s.has_control()


def test_a_variable_moves_by_one_and_by_ten():
    s = on_the_map()
    c = s.console
    assert s.variable(THE_VARIABLE) == 0
    step(c, "start")
    # The variables' page of 2301 to 2400.
    to_page(s, switch_pages(s) + (THE_VARIABLE - 1) // 100)
    to_range(s, (THE_VARIABLE - 1) % 100 // 10)
    step(c, "a", *["down"] * ((THE_VARIABLE - 1) % 10))
    step(c, "right", "right", "r", "left")
    assert s.variable(THE_VARIABLE) == 11
    golden("debug-screen-variable-2346", c.image(), SNES9X)


def test_l_and_r_jump_to_a_section_s_first_page():
    """taro, 2026-12-13: in the ranges L and R jump to a section's first
    page —the switches', the variables', the state's—, round, as left and
    right flip one page. R goes to the next section's first page, L to the
    current section's when not on it and else to the previous one's, and
    either puts the cursor on the first range. In the list L and R stay a
    variable's ten: `test_a_variable_moves_by_one_and_by_ten`."""
    s = on_the_map()
    c = s.console
    switches = switch_pages(s)
    state = s.symbol("DBG_PAGES")
    assert 2 < switches < state - 2, "the test game has several pages of each"
    step(c, "start")
    to_page(s, 0)

    def where():
        return byte(s, "DBG_PAGE"), byte(s, "DBG_RANGE")

    step(c, "r")
    assert where() == (switches, 0), "R from the switches"
    step(c, "r")
    assert where() == (state, 0), "R from the variables"
    step(c, "r")
    assert where() == (0, 0), "R from the state's page goes round"
    step(c, "l")
    assert where() == (state, 0), "L from the first page goes round"
    step(c, "l")
    assert where() == (switches, 0), "L from the state's page"
    # Off a section's first page, and down two ranges: L goes back to the
    # section's first page, on its first range.
    step(c, "right", "right", "down", "down")
    assert where() == (switches + 2, 2)
    step(c, "l")
    assert where() == (switches, 0), "L in the variables, off their first"
    step(c, "l")
    assert where() == (0, 0), "L from the variables' first page"
    step(c, "right", "l")
    assert where() == (0, 0), "L in the switches, off their first"


# How many frames a step takes to show whole, at most, on the suite's
# snes9x —from its first held frame to the last that changed—: a range
# step, a page flip and a step in the list. Measured on A Blurred Line on
# 2026-11-28: 22 to 24, 31 to 35 and 4; at 7e13f372 of the-advocate,
# before the wide mode's two stages and the ranges' blocks, 34 to 35, 52
# to 53 and 4.
STEP_FRAMES = {"range": 26, "page": 38, "list": 5}


def settled_after(console, tap, frames=90):
    """Frames from `tap`, held two frames, to the last frame the screen
    changed on."""
    last, settled = console.image().tobytes(), 0
    for n in range(1, frames + 1):
        console.hold(*((tap,) if n <= 2 else ()))
        console.run(1)
        now = console.image().tobytes()
        if now != last:
            settled = n
        last = now
    return settled


def test_a_step_shows_whole_in_what_it_measured():
    """taro, 2026-11-28: the screen lagged on every input —half a second a
    range step, most of a second a page flip—. A row of the 512-wide text
    layer waited for the last row's quads to go up, eight a vblank, with
    nothing to do: now it typesets in a second stage while they go up,
    twelve a vblank —see the wide mode in the runtime's text_layer.s, and
    the task `the-debug-screen-takes-half-a-second-per-step`—. Three range
    steps, two page flips, and into the list and down it."""
    s = on_the_map()
    c = s.console
    step(c, "start")
    seen = []
    for tap, kind in (("down", "range"), ("down", "range"),
                      ("down", "range"), ("right", "page"),
                      ("right", "page"), ("a", "list"), ("down", "list"),
                      ("down", "list")):
        frames = settled_after(c, tap)
        seen.append((tap, frames))
        assert 0 < frames <= STEP_FRAMES[kind], (
            "a %s step took %d frames to show whole, more than %d: %s"
            % (kind, frames, STEP_FRAMES[kind], seen))


def test_a_step_reads_its_letters_with_one_seek():
    """The screen's font is only in the `.msu`, and its cache read each
    letter it did not hold with a seek of its own: 30 to 80 a step. A seek
    is instant on the suite's cores, some three frames of the screen's
    loop in Mednafen —measured— and a card read on the FX Pak, so a step
    took two to five seconds there. Since 2026-11-28 the converter writes
    each range's letters together and the screen reads them with one seek
    —`block_load` in the runtime's debug_screen.s—: a range step seeks
    once, and a page flip twice, its names and its range's letters.
    Counted on the audited bsnes, which logs the MSU-1's accesses."""
    require(AUDIT)
    s = on_the_map(core=AUDIT, options=ACCURATE)
    c = s.console
    step(c, "start")
    c.forget_msu_accesses()
    for tap, expected in (("down", 1), ("down", 1), ("right", 2),
                          ("down", 1), ("left", 2)):
        seeks = 0
        for n in range(SETTLE):
            c.hold(*((tap,) if n < 2 else ()))
            c.run(1)
            seeks += sum(1 for a in c.msu_accesses()
                         if a.kind == retro.MsuAccess.WRITE and a.reg == 3)
        assert seeks == expected, (
            "%s seeked the .msu %d times, where %d read what it shows"
            % (tap, seeks, expected))


def halves(s, image):
    """Each scanline of `image` cut in two at the ranges' window's right
    edge: the ranges' part and the list's. The cursor bars move in the
    vblank and the text some frames later, so a scanline is only ever the
    old one or the new one window by window, not whole."""
    width, height = image.size
    split = s.symbol("DBG_RANGE_COLS") * 8 * width // 256
    rgb = image.convert("RGB")
    return [(rgb.crop((0, y, split, y + 1)).tobytes(),
             rgb.crop((split, y, width, y + 1)).tobytes())
            for y in range(height)]


def ranges_cells(s):
    """The text layer's tilemap words of the ranges' window, every row's two
    cell rows: which tiles its text is on. The same words are the same
    tiles, not composed again."""
    first = in_the_wram(s.symbol("far_text_layer"))   # TL_MAP, 32 by 28 words
    words = s.console.ram(first, 32 * 28 * 2)
    out = []
    row0 = s.symbol("DBG_ROW0")
    for row in range(row0, row0 + 2 * s.symbol("DBG_ROWS")):
        at = 2 * 32 * row
        out.append(words[at:at + 2 * s.symbol("DBG_RANGE_COLS")])
    return out


def every_frame(s, tap, frames=90):
    """`tap`, and every frame after it until the text settles: the images,
    the one before first."""
    c = s.console
    shots = [c.image()]
    for n in range(frames):
        c.hold(*((tap,) if n < 2 else ()))
        c.run(1)
        shots.append(c.image())
    return shots


def test_scrolling_the_ranges_never_blanks_a_row_nor_composes_them_again():
    """taro, playing on 2026-10-20: going round the ranges a black block
    covered the ranges' lower rows for a moment, and the ranges seemed to be
    drawn again though they had not changed —
    `the-debug-screen-redraws-and-goes-wide` in the tasks—. The list's ten
    rows change at once, the text layer's pool ran out halfway, and its
    early switch blanked every row not typeset yet, the ranges' half too.

    So, frame by frame after each step: every scanline of each window is
    what it was before the step or what it is after it, never a third
    thing; and within a page the ranges' text keeps its tiles. Down, up,
    and up again round to the page's last range; and right, a new page,
    where the ranges do change."""
    s = on_the_map()
    c = s.console
    step(c, "start")
    for tap in ("down", "up", "up", "right"):
        cells = ranges_cells(s)
        shots = every_frame(s, tap)
        before, after = halves(s, shots[0]), halves(s, shots[-1])
        assert before != after, "%s changed nothing on screen" % tap
        for n, shot in enumerate(shots[1:], 1):
            now = halves(s, shot)
            for y, (left, right) in enumerate(now):
                assert left in (before[y][0], after[y][0]), (
                    "after %s, frame %d: the ranges' line %d is neither the "
                    "old one nor the new one" % (tap, n, y))
                assert right in (before[y][1], after[y][1]), (
                    "after %s, frame %d: the list's line %d is neither the "
                    "old one nor the new one" % (tap, n, y))
        if tap != "right":
            assert ranges_cells(s) == cells, (
                "after %s the ranges' text was composed again" % tap)


class Pools:
    """The text layer's two pools of quads in the 512-wide mode, read from
    RAM frame by frame: the least each one had free, and the most it had in
    use —neither free nor waiting for the switch—. A column of text is left
    blank only when its row's pool has none free, so a pool that never got
    to zero never left one blank. See `TL_HI_SPLIT` in the runtime's
    text_layer.s."""

    def __init__(self, s):
        self.s = s
        self.base = in_the_wram(s.symbol("far_text_layer")) - s.symbol("TL_MAP")
        self.capacity = (s.symbol("DBG_QUADS"),
                         s.symbol("TL_HI_LAST_Q") - s.symbol("TL_HI_LOWER_Q"))
        self.least_free = list(self.capacity)
        self.most_used = [0, 0]

    def word(self, name, plus=0):
        at = self.base + self.s.symbol(name) + plus
        low, high = self.s.console.ram(at, 2)
        return low | (high << 8)

    def look(self):
        mine = self.word("TL_POOL")
        counts = {mine: (self.word("TL_FREE_N"), self.word("TL_PEND_N")),
                  1 - mine: (self.word("TL_OTHER"), self.word("TL_OTHER", 2))}
        for pool, (free, waiting) in counts.items():
            self.least_free[pool] = min(self.least_free[pool], free)
            used = self.capacity[pool] - free - waiting
            self.most_used[pool] = max(self.most_used[pool], used)

    def settled(self):
        return (self.word("TL_IDLE_DONE") and not self.word("TL_MAP_DIRTY")
                and not self.word("TL_UP_N"))


@functools.lru_cache(maxsize=1)
def msu_of(rom):
    with open(os.path.splitext(rom)[0] + ".msu", "rb") as file:
        return file.read()


def piece_at(s, label):
    """Where in the `.msu` the piece `label` starts: at its unit of the region,
    its label's low word, of 256 bytes doubled `MSU_SPILL_SHIFT` times."""
    unit = (s.symbol(label) & 0xFFFF) << s.symbol("MSU_SPILL_SHIFT")
    return (s.symbol("MSU_SPILL_AT") + unit) * 256


def block_at(s, page, range_):
    """Where in the `.msu` the block of a page's range starts, as the page's
    piece says after its names: in 256s from the piece's start, whatever the
    region counts in."""
    start = piece_at(s, "dbg_page%d" % page)
    each = 2 if page < switch_pages(s) else 4
    at = start + each * 100 + 2 * range_
    msu = msu_of(s.cartridge.rom)
    return start + 256 * int.from_bytes(msu[at:at + 2], "little")


def the_block_s(s):
    """The block the screen read for the range it shows is the `.msu`'s: how many
    letter-phases it has, and which, those the cache had room for, in the
    slots from the first."""
    page, range_ = byte(s, "DBG_PAGE"), byte(s, "DBG_RANGE")
    at, msu = block_at(s, page, range_), msu_of(s.cartridge.rom)
    n = int.from_bytes(msu[at:at + 2], "little")
    vars_, owners = s.symbol("DBG_VARS_AT"), s.symbol("DBG_CINDEX_AT") \
        + 16 * s.symbol("DBG_GLYPHS")
    # `DBG_BN`.
    read = int.from_bytes(bytes(s.console.ram(0x10000 + vars_ + 16, 2)), "little")
    assert read == n, "page %d, range %d: a block of %d letters, and the .msu's " \
        "has %d" % (page, range_, read, n)
    kept = 2 * min(n, s.symbol("DBG_BSLOTS_N"))
    assert bytes(s.console.ram(0x10000 + owners, kept)) == msu[at + 2:at + 2 + kept], (
        "page %d, range %d: the letters of its block are not the .msu's"
        % (page, range_))


def the_msu_s(s, page):
    """What the screen read from the `.msu` is the `.msu`'s: page `page`'s
    names, in the buffer `DBG_PAGE_AT` points to —none on the state's page,
    `None`—, and every letter the font's cache holds, slot by slot."""
    c = s.console
    msu = msu_of(s.cartridge.rom)

    def piece(label, offset, length):
        at = piece_at(s, label) + offset
        return msu[at:at + length]

    def wram(address, length):
        return bytes(c.ram(0x10000 + address, length))

    page_at = wram(s.symbol("DBG_VARS_AT"), 2)       # `DBG_PAGE_AT`, the first
    if page is not None:
        assert wram(page_at[0] | page_at[1] << 8, s.symbol("DBG_PAGE_MAX")) == \
            piece("dbg_page%d" % page, 0, s.symbol("DBG_PAGE_MAX")), (
                "page %d's names are not the .msu's" % page)
    index = wram(s.symbol("DBG_CINDEX_AT"), 16 * s.symbol("DBG_GLYPHS"))
    held = 0
    for key in range(8 * s.symbol("DBG_GLYPHS")):
        slot = index[2 * key] | index[2 * key + 1] << 8
        if not slot:
            continue
        held += 1
        letter, phase = key >> 3, key & 7
        size = s.symbol("FONT_PRE_CHAR")
        assert wram(slot, size) == \
            piece("dbg_pre%d" % phase, letter * size, size), (
                "letter %d at phase %d is not the .msu's" % (letter, phase))
    assert held, "the font's cache holds no letter"


@pytest.mark.parametrize("on", (CARTRIDGE, LINT))
def test_no_range_runs_out_of_quads(on):
    """Every range of every page, one step at a time, and every frame each
    of the text layer's two pools has a quad free: no column of text was
    left blank for want of one; and on each page, what the screen read from
    the `.msu` is the `.msu`'s, each range's block too. On `lint-debug` as
    well, whose pieces are past 16 MB of the `.msu`, where the region counts in
    512s and what is inside a piece in 256s all the same: until 2026-12-25 the
    two were added, and Unterwegs in Düsterburg's screen read its blocks
    from another place of the file. A Blurred Line walks its own names in its
    `test_debug_screen_ranges.py`, and the other ports theirs in the ports'
    `tests/`."""
    s = on_the_map() if on == CARTRIDGE else boot(SNES9X, on=on, msu=True)
    assert s.symbol("MSU_SPILL_SHIFT") == (on == LINT)
    c = s.console
    step(c, "start")
    pools = Pools(s)
    seen = set()

    def press(button):
        for n in range(240):
            c.hold(*((button,) if n < 2 else ()))
            c.run(1)
            pools.look()
            if n > 4 and pools.settled():
                return
        raise AssertionError("page %d, range %d: the text did not settle"
                             % (byte(s, "DBG_PAGE"), byte(s, "DBG_RANGE")))

    for _ in range(s.symbol("DBG_PAGES")):
        for _ in range(byte(s, "DBG_RANGES")):
            seen.add((byte(s, "DBG_PAGE"), byte(s, "DBG_RANGE")))
            the_block_s(s)
            press("down")
        the_msu_s(s, byte(s, "DBG_PAGE"))
        press("right")
    expected = (-(-s.symbol("DBG_SWITCHES") // 10)
                + -(-s.symbol("DBG_VARIABLES") // 10))
    assert len(seen) == expected, (len(seen), expected)
    assert min(pools.least_free) > 0, (
        "a pool ran out: least free %s, most in use %s of %s"
        % (pools.least_free, pools.most_used, pools.capacity))


def with_the_msu(s, tmp_path, msu):
    """A copy of the ROM of `s` with `msu` beside it."""
    sfc = os.path.join(str(tmp_path), os.path.basename(s.cartridge.rom))
    shutil.copyfile(s.cartridge.rom, sfc)
    with open(os.path.splitext(sfc)[0] + ".msu", "wb") as file:
        file.write(msu)
    return sfc


@pytest.mark.parametrize("count", (0xFFFF, 0x8000, 0x7FFF, None))
def test_a_block_that_says_too_many_letters_is_not_read(tmp_path, core, count):
    """How many letters a block has comes from the `.msu`, and its DMA has to
    end inside the cache: a block that says more than fit is not read at all,
    its letters go through the ring, a seek each, and the screen shows the
    same. Until 2026-12-25 the DMA went round the WRAM, over the stack and
    the variables, and the game hung: taro's report of Unterwegs in
    Düsterburg. The counts, at each place twice as many overflows, and
    `None`, one more than the converter's longest block."""
    one = on_the_map(core=core)
    count = count or one.symbol("DBG_BLOCK_MAX") + 1
    msu = bytearray(msu_of(one.cartridge.rom))
    at = block_at(one, 0, 1)
    msu[at:at + 2] = count.to_bytes(2, "little")

    def second_range(s):
        step(s.console, "start", "down")
        assert byte(s, "DBG_RANGE") == 1
        s.console.run(SETTLE)
        return s.console.image().tobytes()

    whole = second_range(one)
    other = on_the_map(rom=with_the_msu(one, tmp_path, msu), core=core)
    assert second_range(other) == whole, "the screen is not the same without the block"
    # And the map comes back, and goes on.
    run_hardware(other.console, 90, ("b:2",))
    assert not other.byte("menu_open")
    before = cell(other)
    walk(other, *TO_THE_GATE[0])
    assert cell(other) != before


def menu_rows(s):
    """The pause menu's rows' commands: `CM_ROW_CMD`, `CM_ROWS` of them."""
    n = s.console.ram(in_the_wram(s.symbol("CM_ROWS")), 1)[0]
    return list(s.console.ram(in_the_wram(s.symbol("CM_ROW_CMD")), n))


def start_opens(s):
    """START, and whether the screen came up: `menu_open`, which the
    harness reads while it is."""
    step(s.console, "start")
    return bool(s.byte("menu_open"))


def test_without_the_msu_1_start_does_not_open_it(tmp_path):
    """The screen's font and names are only in the `.msu`: without the
    MSU-1 START does nothing, and so with a `.msu` whose region is another
    build's —its signature, `msu_spill_signature`, changed—. With the
    build's own it opens: the control. And the pause menu is the same with
    the `.msu` and without it, RM2k's rows ending in End Game: the screen
    was its last row until 2026-12-11, offered only with the `.msu`."""
    def rows_on(s):
        run_hardware(s.console, *OPEN_MENU)
        assert s.byte("menu_open")
        return menu_rows(s)

    assert start_opens(on_the_map())
    assert not start_opens(on_the_map(msu=False))
    with_it, without = rows_on(on_the_map()), rows_on(on_the_map(msu=False))
    assert with_it == without, (with_it, without)
    assert with_it[-1] == on_the_map().symbol("MENU_END")
    one = on_the_map()
    msu = bytearray(msu_of(one.cartridge.rom))
    msu[one.symbol("MSU_SPILL_AT") * 256] ^= 0xFF
    assert not start_opens(on_the_map(rom=with_the_msu(one, tmp_path, msu)))


# What the weathercock leaves: `TintScreen` 100, 100, 100 at 40 of
# saturation, and the weakest rain.
TINT = (100, 100, 100, 40)


def state(s):
    """`dbg_off`, and `dbg_kept`'s tint, timer and weather."""
    def far(name, n):
        return list(s.console.ram(in_the_wram(s.symbol(name)), n))
    kept = far("dbg_kept", 7)
    return far("dbg_off", 1)[0], tuple(kept[:4]), kept[4], tuple(kept[5:])


def live(s):
    """The tint, whether the timer shows and the weather, as the screen has
    them: the type, the strength and how many drops."""
    tint = tuple(s.byte(n) for n in ("tint_r", "tint_g", "tint_b", "tint_s"))
    weather = s.console.ram(in_the_wram(s.symbol("far_weather")), 3)
    return tint, s.byte("timer_visible"), tuple(weather)


def test_the_state_s_switches_force_it_off_and_give_it_back():
    """The screen's last page: `Tint`, `Timer` and `Weather`, `[ON]` while
    the game has its way. A forces each one off —the screen neutral, the
    timer hidden, no rain— and keeps what the game wanted, and A again gives
    it back; the map takes it when the screen closes. taro asked for it
    to bisect lag in their own game: see
    `tasks/debug-switches-for-the-global-state.md` in the-advocate-work.

    The weathercock, right of the start, leaves the state: a dusk tint, a
    minute and a half on the timer, shown, and the weakest rain."""
    s = on_the_map()
    c = s.console
    walk_and_talk(s, "right")
    close_the_boxes(s)
    s.run(20)
    rain = (s.symbol("WEATHER_RAIN"), 0, s.symbol("RAIN_DROPS_0"))
    game = (TINT, 1, rain)
    assert live(s) == game
    # Left from the first page goes round to the last: the state's. A, into
    # its list.
    step(c, "start", "left", "a")
    golden("debug-screen-state", c.image(), SNES9X)
    assert state(s)[0] == 0
    # Each forced off, one at a time.
    step(c, "a")
    assert live(s)[0] == (100, 100, 100, 100)
    assert state(s)[:2] == (s.symbol("DBG_OFF_TINT"), TINT)
    step(c, "down", "a")
    assert live(s)[1] == 0 and state(s)[2] == 1
    step(c, "down", "a")
    assert live(s)[2] == (0, 0, 0) and state(s)[3] == rain[:2]
    golden("debug-screen-state-off", c.image(), SNES9X)
    # Back on the map, all three still off, and the game's kept.
    step(c, "b")
    run_hardware(c, 90, ("b:2",))
    assert not s.byte("menu_open")
    assert live(s) == ((100, 100, 100, 100), 0, (0, 0, 0))
    assert state(s) == (s.symbol("DBG_OFF_TINT") | s.symbol("DBG_OFF_TIMER")
                        | s.symbol("DBG_OFF_WEATHER"), TINT, 1, rain[:2])
    # And given back, all three: what the game wanted, as it was.
    step(c, "start", "a", "a", "down", "a", "down", "a")
    step(c, "b")
    run_hardware(c, 90, ("b:2",))
    assert state(s)[0] == 0
    assert live(s) == game


# --- the PPU's flags -----------------------------------------------------------
#
# The NMI reads `STAT77` once a frame and counts the frames with more than 32
# objects on a line —range over— or more than 34 slivers —time over—; the
# state's page shows them under its switches, and A zeroes one. See "The
# PPU's flags" in `runtime/debug_switches.s` and
# `tasks/maps-with-more-objects-on-a-line-than-the-ppu-draws.md` in
# the-advocate-work. The observatory's ten stargazers stand in one row.

FRAMES = 120


def counts(s):
    """`dbg_range_over` and `dbg_time_over`."""
    def word(name):
        low, high = s.console.ram(in_the_wram(s.symbol(name)), 2)
        return low | high << 8
    return word("dbg_range_over"), word("dbg_time_over")


def obsel(s, map_):
    """The map's `OBSEL`, from its record in `map_table`."""
    with open(s.cartridge.rom, "rb") as f:
        rom = f.read()
    from battle import in_the_rom
    k = in_the_rom(s.symbol("map_table") + s.cartridge.maps.index(map_)
                   * s.symbol("MAP_STRIDE") + s.symbol("M_OBSEL_VALUE"))
    return rom[k]


def predicted(s, frames):
    """Runs `frames` hardware frames and says how many of them the PPU should
    flag, from the OAM the ROM leaves in its shadow each frame —the one the
    next vblank uploads—, counted with `ppu_objects`: (range over, time
    over)."""
    value = obsel(s, s.map_())
    ranges = times = 0
    for _ in range(frames):
        s.console.run(1)
        oam = s.console.ram(s.symbol("oam"), 512)
        high = s.console.ram(s.symbol("oam_high"), 32)
        flags = ppu_objects.flags(ppu_objects.per_line(
            ppu_objects.objects(oam, high, value)))
        ranges += bool(flags & 0x40)
        times += bool(flags & 0x80)
    return ranges, times


def test_the_frames_the_ppu_drops_objects_are_counted():
    """At the outfitter's, a few characters: nothing counted. Through the
    gate, at the observatory, every frame its stargazers are on screen goes
    over by slivers, and the count follows what the OAM predicts frame by
    frame —give or take the two frames between the shadow, the upload and
    the drawing—."""
    s = on_the_map()
    # Counted from here and not from zero: snes9x flags range over on the
    # boot's first frames, before the first map is up and with the OAM all
    # zeros —128 objects on line 0—, and bsnes does not.
    before = counts(s)
    assert predicted(s, FRAMES) == (0, 0)
    assert counts(s) == before, (
        "the outfitter's went over: %s to %s" % (before, counts(s)))
    for direction, cells in TO_THE_GATE:
        walk(s, direction, cells)
    s.until("control at the observatory",
            lambda: s.map_() == OBSERVATORY and s.has_control(), 600)
    s.run(20)
    before = counts(s)
    expected = predicted(s, FRAMES)
    after = counts(s)
    assert expected[1] > FRAMES // 2, (
        "the observatory no longer goes over by slivers (%d of %d frames)"
        % (expected[1], FRAMES))
    for k, name in enumerate(("range over", "time over")):
        seen = after[k] - before[k]
        assert abs(seen - expected[k]) <= 2, (
            "%s counted on %d frames, and the OAM says %d"
            % (name, seen, expected[k]))


def test_the_state_s_page_shows_the_counts_and_a_zeroes_one():
    """The counts under the state's switches, right-aligned like a
    variable's value, and A on `Time over` zeroes it and nothing else."""
    s = on_the_map()
    c = s.console
    # Written from outside, and not counted at the observatory: what the
    # page shows is how a count of four digits and one of three line up,
    # and a count played to would move with every frame of timing.
    for name, value in (("dbg_range_over", 123), ("dbg_time_over", 4567)):
        c.write_ram(in_the_wram(s.symbol(name)), [value & 0xFF, value >> 8])
    step(c, "start", "left", "down", "a", "down")
    golden("debug-screen-state-counts", c.image(), SNES9X)
    step(c, "a")
    assert counts(s) == (123, 0)



def flagged(s, obsel):
    """The lines of the OAM the ROM left in its shadow —the one the next
    vblank uploads, or, on a screen that uploads none, the one it did— that
    any emulator would flag, line 224 included: see `FLAGGED_LINES` in
    `ppu_objects`. As (line, objects, slivers)."""
    oam = s.console.ram(s.symbol("oam"), 512)
    high = s.console.ram(s.symbol("oam_high"), 32)
    counts = ppu_objects.per_line(ppu_objects.objects(oam, high, obsel),
                                  lines=ppu_objects.FLAGGED_LINES)
    return [(line, n, sl) for line, n, sl, _ in ppu_objects.over(counts)]


def test_the_counts_stay_still_where_nothing_crowds(core):
    """taro, on 2026-12-10, in Vampires Dawn on Mesen2: `Range over` went up
    one a frame on the map, on the pause menu and with the debug screen up,
    with nothing crowded on any of them. Every OAM hid its unused objects
    at Y 224, which Mesen2 and bsnes's accurate PPU evaluate —for line
    225, which is not shown— and the cores here do not: a hundred objects
    in range on it. Here, on the outfitter's map, its pause menu, and the
    debug screen START opens over the map, no line of the OAM goes over
    with line 224 counted, and the counts do not move. The accurate PPU's count is
    `test_the_state_s_page_reads_its_letters_with_four_seeks`'s."""
    s = on_the_map(core=core)
    menu = s.symbol("SLOT_VRAM") // 0x2000      # `menu_exp_paint`'s OBSEL
    before = counts(s)
    s.run(10)
    assert flagged(s, obsel(s, OUTFITTER)) == [], "on the map"
    run_hardware(s.console, *OPEN_MENU)
    assert flagged(s, menu) == [], "on the pause menu"
    run_hardware(s.console, 90, ("b:2",))
    assert not s.byte("menu_open")
    step(s.console, "start")
    assert s.byte("menu_open")
    assert flagged(s, obsel(s, OUTFITTER)) == [], "on the debug screen"
    at = counts(s)
    run_hardware(s.console, FRAMES)
    assert counts(s) == at == before, (
        "the counts moved: %s on the map, %s on the screen, %s after %d "
        "frames of it" % (before, at, counts(s), FRAMES))


# --- the map the hero is on ----------------------------------------------------
#
# Under the state's rows, out of the cursor's reach: `Map 0054: Outfitter`.
# taro asked for it on 2026-12-09: see
# `tasks/the-debug-screen-shows-the-map-s-name-and-id.md` in
# the-advocate-work, and "the map the hero is on" in the runtime's
# debug_switches.s. The observatory's name in the tree is long and German
# on purpose: `ß`, `ü` and `Ö`, which the debug font draws, and more than
# the row holds.

OBSERVATORY_NAME = "Ölberg: Sternwarte, Straße über dem langen Weg dahinter " \
    "und noch weiter"


def map_record(s):
    """The map's name as the `.msu` has it, its length byte and its
    letters: `dbg_maps`' record for `map_current`."""
    msu = msu_of(s.cartridge.rom)
    start = piece_at(s, "dbg_maps")
    k = start + 4 * s.word("map_current")
    unit, at = (int.from_bytes(msu[k + n:k + n + 2], "little") for n in (0, 2))
    at += start + unit * 256
    return msu[at:at + 1 + msu[at]]


def map_name_read(s, length):
    """What the screen read of the record's name, in its WRAM."""
    return bytes(s.console.ram(0x10000 + s.symbol("DBG_MAP_NAME_AT"), length))


# The state's page's words in the ranges' window: `STATE_LABELS` in
# rm2k-snes-screens.
SETTINGS, INFO = 0, 1


def the_state_s_page(s):
    """START, the debug screen, left to its last page and down to `Info`,
    where the build, the map and the hero's cell are. The PPU's counts
    zeroed first: snes9x flags the boot's first frames and bsnes does not
    —see `test_the_frames_the_ppu_drops_objects_are_counted`—, and the
    goldens are the same for both."""
    for name in ("dbg_range_over", "dbg_time_over"):
        s.console.write_ram(in_the_wram(s.symbol(name)), [0, 0])
    step(s.console, "start")
    to_page(s, s.symbol("DBG_PAGES"))
    to_range(s, INFO)


def cell(s):
    """The cell the hero is on, as the state's page writes it."""
    return s.word("tile_x"), s.word("tile_y")


def test_the_state_s_page_says_which_map_the_hero_is_on(core):
    """The outfitter's id and name, and through the gate the observatory's,
    cut where the row ends; on both cores, against the same goldens. The
    name the screen read is the `.msu`'s record of the map. And under it
    the hero's cell, as the editor numbers it: at the outfitter's the
    start, and at the observatory where its gate's `Teleport` puts him,
    `[53, 10, 8, 1]` in `src/maps/Map0054.json` —taro's, on 2026-12-13: see
    `tasks/the-debug-screen-shows-the-hero-s-position.md` in
    the-advocate-work—."""
    s = on_the_map(core=core)
    the_state_s_page(s)
    golden("debug-screen-state-map", s.console.image(), core)
    assert map_record(s) == b"\x09Outfitter" == map_name_read(s, 10)
    assert cell(s) == (10, 7)
    # Out of the screen, from its ranges.
    run_hardware(s.console, 90, ("b:2",))
    assert not s.byte("menu_open")
    for direction, cells in TO_THE_GATE:
        walk(s, direction, cells)
    s.until("control at the observatory",
            lambda: s.map_() == OBSERVATORY and s.has_control(), 600)
    s.run(20)
    the_state_s_page(s)
    # The stargazers went over on the map, before START took them out of
    # the OAM, a count that depends on the core: zeroed again, and the page
    # composed again with A, into its list.
    for name in ("dbg_range_over", "dbg_time_over"):
        s.console.write_ram(in_the_wram(s.symbol(name)), [0, 0])
    step(s.console, "a")
    golden("debug-screen-state-map-cut", s.console.image(), core)
    assert cell(s) == (10, 8), "where the observatory's gate leads"
    record = map_record(s)
    assert 20 < record[0] < len(OBSERVATORY_NAME), record
    assert map_name_read(s, len(record)) == record


def test_the_state_s_page_says_the_map_past_16_mb(core):
    """The meadow's name on `lint-debug`, whose pieces are past 16 MB of the
    `.msu`: see `test_no_range_runs_out_of_quads`."""
    s = boot(core, on=LINT, msu=True)
    assert s.symbol("MSU_SPILL_SHIFT") == 1
    the_state_s_page(s)
    record = map_record(s)
    assert record[0] and map_name_read(s, len(record)) == record
    the_msu_s(s, None)


def test_the_state_s_page_reads_its_letters_with_four_seeks():
    """Into the state's page, four seeks: where the map's record is, the
    record —its name, and its letters right after—, the page's own block,
    and the block of the build id's letters the page's lacks. Neither the
    map's letters nor the id's are read one at a time, a seek each, which
    is what `test_a_step_reads_its_letters_with_one_seek` keeps away from
    the other pages. The hero's cell's are, the ones the cache lacks.

    The id's block is the fourth since 2026-12-12: it went after the page's
    own block's letters, one seek with them, and moved everything after it
    in the `.msu` with the id —see
    `a-debug-screen-cartridge-moves-with-the-build-s-id` in the tasks—;
    now it is a piece of its own, last in the `.msu`.

    Until 2026-12-10 this counted a fourth, which it said was the `0` of
    the counts: it was a digit of a count that climbed every frame on this
    core, whose accurate PPU evaluates line 224, where every OAM hid its
    objects —`test_the_counts_stay_still_where_nothing_crowds`—. The `0`
    asks none: it is in the cache already. A count of 7, written in its
    place, asks one on the frame the counts are written."""
    require(AUDIT)
    s = on_the_map(core=AUDIT, options=ACCURATE)
    c = s.console
    step(c, "start")
    assert byte(s, "DBG_PAGE") == 0
    # The PPU's counts are written right-aligned, like a variable's value,
    # whose digits are in no block and go through the ring a seek each; at
    # 0, which the cache has, none.
    for name in ("dbg_range_over", "dbg_time_over"):
        c.write_ram(in_the_wram(s.symbol(name)), [0, 0])
    c.forget_msu_accesses()
    seeks = 0
    for n in range(SETTLE):
        c.hold(*(("left",) if n < 2 else ()))
        c.run(1)
        seeks += sum(1 for a in c.msu_accesses()
                     if a.kind == retro.MsuAccess.WRITE and a.reg == 3)
    assert byte(s, "DBG_PAGE") == s.symbol("DBG_PAGES")
    assert byte(s, "DBG_RANGE") == SETTINGS
    assert seeks == 4, "into the state's page, %d seeks" % seeks
    # And down to `Info`, five for the hero's cell, `Hero at (10, 7)`
    # —since 2026-12-13—, which `Settings` does not show (since
    # 2026-12-20): its numbers move with the cell, so their letters are in
    # no block and go through the ring, as a variable's value does; five of
    # them are not in the cache at the phases this cell puts them. Three
    # until the page's rows lost their numbers, the same day: `0001:` to
    # `0006:` put digits in its block, two of which this cell's happened to
    # match. The page's blocks are read once for all its ranges: none more.
    seeks = 0
    for n in range(SETTLE):
        c.hold(*(("down",) if n < 2 else ()))
        c.run(1)
        seeks += sum(1 for a in c.msu_accesses()
                     if a.kind == retro.MsuAccess.WRITE and a.reg == 3)
    assert byte(s, "DBG_RANGE") == INFO
    assert seeks == 5, "down to Info, %d seeks" % seeks


# --- which build the ROM is ------------------------------------------------------
#
# The ROM's id —the tools' commit and the game's—, in the ROM, in the WRAM
# from boot, in each save the ROM writes and on the state's page above the
# map's row; and under it, once a save another build wrote is loaded, that
# one's. taro asked for it on 2026-12-11: see
# `tasks/a-build-does-not-say-which-it-is.md` in the-advocate-work, and
# build_id.s in the runtime. The test game's id is fixed, `[rom]
# fixed_build_id` in its `advocate.toml`, so the state's page's goldens do
# not move on every commit.

MAGIC = b"BUILD:"
HALF = 9
# The test game's, as its `advocate.toml` fixes it: every hex digit and the
# `+`, which the goldens show.
OURS = ("0123abcd+", "456789ef")
# Another build's: what a save from an older build of the game says.
OTHER = ("11111111", "2222aaaa+")


def id_bytes(tools, game):
    return tools.ljust(HALF).encode() + game.ljust(HALF).encode()


def the_build_built():
    """The id `advocate build` says it gave the cartridges."""
    root = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
    with open(os.path.join(root, "build", "advocate.json")) as file:
        build = json.load(file)["build"]
    return build["tools"], build["game"]


def the_build_ram(s):
    """The magic, the ROM's id and the loaded save's, from the WRAM."""
    at = in_the_wram(s.symbol("build_ram"))
    return bytes(s.console.ram(at, len(MAGIC) + 4 * HALF))


def test_the_build_s_id_is_in_the_rom_the_wram_the_save_and_the_screen(core):
    """The id in the `.sfc`, once, after its magic; in the WRAM from boot,
    with no save's; on the state's page; in the header of the slot the
    pause menu saves to. And a save whose header says another build loads
    —the id is to read, not to refuse— and the page says that build
    too."""
    assert the_build_built() == OURS
    ours = id_bytes(*OURS)
    s = on_the_map(core=core)
    try:
        with open(s.cartridge.rom, "rb") as file:
            assert file.read().count(MAGIC + ours) == 1
        assert the_build_ram(s) == MAGIC + ours + bytes(2 * HALF)
        the_state_s_page(s)
        golden("debug-screen-state-map", s.console.image(), core)
        run_hardware(s.console, 90, ("b:2",))
        s.until_control()
        save_through_the_menu(s)
        header = s.symbol("SRAM_BUILD") - s.symbol("SRAM_WINDOW")
        assert s.console.sram(header, 2 * HALF) == ours
        # Another build's save: its id is outside what the CRC covers, so
        # it loads as this build's would.
        s.console.write_sram(header, id_bytes(*OTHER))
        s.reset()
        s.until("control at the outfitter's",
                lambda: s.map_() == OUTFITTER and s.has_control(), 600)
        s.run(40)
        assert the_build_ram(s) == MAGIC + ours + id_bytes(*OTHER)
        the_state_s_page(s)
        golden("debug-screen-state-another-build-s-save", s.console.image(),
               core)
    finally:
        forget_saves(s)


# --- saving from the screen --------------------------------------------------------
#
# The state's page's `Save now`: the slot screen in save mode, whatever the
# game allows, and a page halfway through running saved with the game. taro
# asked for it on 2026-12-13, so that a bug report carries a `.srm` from
# where the game forbids saving: see
# `tasks/the-debug-screen-lets-the-game-save-anywhere.md` in
# the-advocate-work, and "Saving from here" in the runtime's
# debug_switches.s. The hourglass, two cells below the start and left,
# forbids saving, waits five seconds and turns switch 1995 on.

ABOVE_THE_HOURGLASS = (10, 9)
THE_HOURGLASS_S_SWITCH = 1995
NO_SAVE = 0x01


def to_the_hourglass(s):
    """Down from the start beside the hourglass, and A on it: its page
    runs."""
    walk(s, "down", 2)
    assert s.cell() == ABOVE_THE_HOURGLASS
    walk_and_talk(s, "left")


def forbidden(s):
    return bool(s.console.ram(in_the_wram(s.symbol("far_access")), 1)[0]
                & NO_SAVE)


# The state's page's actions, in the ranges' window under `Settings` and
# `Info`, in the converter's order —`STATE_ACTIONS` in rm2k-snes-screens—:
# range 2 on.
SAVE_NOW, OPEN_MENU_NOW = 2, 3
# `Open menu`'s request in `dbg_off`, which `dbg_keys` serves once the
# screen has closed and the map is back.
DBG_MENU_NOW = 0x20


def to_the_action(s, k):
    """START, the state's page, and down its ranges' window to action
    `k`."""
    the_state_s_page(s)
    assert s.symbol("DBG_STATE_ACTIONS") == 2
    to_range(s, k)


def save_now(s, name):
    """START, the state's page and down to `Save now`; A there leaves the
    screen for the slot screen, `name` its golden, and slot 0 is picked:
    the map comes back."""
    to_the_action(s, SAVE_NOW)
    c = s.console
    run_hardware(c, 90, ("a:2",))
    assert s.byte("menu_open"), "no slot screen after Save now"
    golden(name, c.image(), s.core)
    tap(s, "a")
    c.run(TITLE_HEADROOM)
    for _ in range(60):
        if not s.byte("menu_open"):
            break
        c.run(1)
    assert not s.byte("menu_open"), "the slot screen did not close"


def loaded(s):
    """The console reset: a cartridge without a title loads slot 0 on its
    own."""
    s.reset()
    s.until("the saved game at the outfitter's",
            lambda: s.map_() == OUTFITTER, 600)


def test_save_now_saves_where_the_game_forbids_it(core):
    """The hourglass's page over —saving forbidden, the switch on—, `Save
    now` saves all the same, and the ban stays the game's: still on, on the
    map and in the save. The slot screen opened from the screen, and the
    map that comes back, against their goldens."""
    s = on_the_map(core=core)
    try:
        to_the_hourglass(s)
        s.until("the hourglass's page over",
                lambda: s.switch(THE_HOURGLASS_S_SWITCH) and s.has_control(),
                600)
        assert forbidden(s)
        save_now(s, "debug-screen-save-now-slots")
        s.until_control()
        golden("debug-screen-save-now-back", s.console.image(), core)
        assert s.cell() == ABOVE_THE_HOURGLASS and forbidden(s)
        loaded(s)
        s.until_control()
        assert s.cell() == ABOVE_THE_HOURGLASS
        assert s.switch(THE_HOURGLASS_S_SWITCH) and forbidden(s)
        assert not s.running_a_page()
    finally:
        forget_saves(s)


def test_the_weather_forced_off_is_saved_as_the_game_has_it(core):
    """The rain of the weathercock, forced off on the state's page and the
    game saved like that: what is saved is the game's rain, and the map stays
    dry after saving. Loaded, it rains: the switches are the session's, and
    not the game's."""
    s = on_the_map(core=core)
    c = s.console
    try:
        walk_and_talk(s, "right")
        close_the_boxes(s)
        rain = (s.symbol("WEATHER_RAIN"), 0, s.symbol("RAIN_DROPS_0"))
        step(c, "start", "left", "a", "down", "down", "a", "b")
        run_hardware(c, 90, ("b:2",))
        assert state(s)[0] == s.symbol("DBG_OFF_WEATHER")
        assert live(s)[2] == (0, 0, 0)
        save_through_the_menu(s)
        assert live(s)[2] == (0, 0, 0), "saving gave the rain back"
        loaded(s)
        s.until_control()
        assert live(s)[2] == rain
    finally:
        forget_saves(s)


def test_save_now_inside_a_page_goes_on_with_it_when_loaded(core):
    """START while the hourglass waits: the page is saved with the game, as
    `OpenSaveMenu` saves its own, and loading it goes on with the command
    after the `Wait` —whose frames left are not saved—, which turns the
    switch on."""
    s = on_the_map(core=core)
    try:
        to_the_hourglass(s)
        s.until("the hourglass's wait",
                lambda: s.word("ev_waiting") > 100, 60)
        save_now(s, "debug-screen-save-now-slots")
        assert s.running_a_page() and not s.switch(THE_HOURGLASS_S_SWITCH)
        loaded(s)
        s.until("the page going on",
                lambda: s.switch(THE_HOURGLASS_S_SWITCH), 30)
        s.until_control()
        assert s.cell() == ABOVE_THE_HOURGLASS and forbidden(s)
    finally:
        forget_saves(s)


# --- the pause menu from the screen ----------------------------------------------
#
# The state's page's `Open menu`: RM2k's pause menu, whatever
# `ChangeMainMenuAccess` says and whether a page runs. taro asked for it on
# 2026-12-14, to look at the party, the items and the equipment as the engine
# holds them in games that bring their own menu: see
# `tasks/the-debug-screen-opens-the-pause-menu.md` in the-advocate-work, and
# "The actions" in the runtime's debug_switches.s.

def open_menu_now(s):
    """START, the state's page and down to `Open menu`; A there leaves the
    screen, the map comes back and the pause menu opens over it."""
    to_the_action(s, OPEN_MENU_NOW)
    c = s.console
    run_hardware(c, 2, ("a:0",))
    assert byte(s, "dbg_off") & DBG_MENU_NOW, "A on Open menu asked nothing"
    for _ in range(240):
        c.run(1)
        if s.byte("menu_open") and not byte(s, "dbg_off") & DBG_MENU_NOW:
            break
    run_hardware(c, 90)
    assert s.byte("menu_open"), "no pause menu after Open menu"


def test_open_menu_opens_the_pause_menu_where_the_game_closes_it(core):
    """At the camp, whose night watch closes the menu: B no longer opens
    it, and `Open menu` does —the menu RM2k draws, with the cartridge's
    party and gold, against its golden—. B closes it, and the camp is back
    with the menu still closed: the ban stays the game's."""
    s = on_the_map(core=core)
    c = s.console
    s.go_to_map(CAMP, *BELOW_THE_LANDING)
    s.until("control at the camp",
            lambda: s.map_() == CAMP and s.has_control(), 600)
    talk(s, "right")
    s.until("the night watch's box", s.box_up, 300)
    s.press("a")
    choose(s, THE_MENU)
    s.until_control()
    access = c.ram(in_the_wram(s.symbol("far_access")), 1)[0]
    assert access & NO_MENU, "the night watch did not close the menu"
    run_hardware(c, 60, ("b:2",))
    assert not s.byte("menu_open"), "B opened the pause menu while closed"
    cell = s.cell()
    open_menu_now(s)
    golden("debug-screen-open-menu", c.image(), core)
    run_hardware(c, 90, ("b:2",))
    assert not s.byte("menu_open"), "B did not close the pause menu"
    s.until_control()
    assert s.map_() == CAMP and s.cell() == cell
    # The camp as START leaves it: the menu takes nothing with it.
    golden("debug-screen-start-back-at-the-camp", c.image(), core)
    access = c.ram(in_the_wram(s.symbol("far_access")), 1)[0]
    assert access & NO_MENU, "Open menu opened the menu for the game"


def test_open_menu_inside_a_page_and_the_page_goes_on():
    """START while the hourglass's page waits, where RM2k's B would wait for
    the page: `Open menu` opens the menu all the same, B closes it, and the
    page goes on with the command after the `Wait`, which turns its switch
    on."""
    s = on_the_map()
    to_the_hourglass(s)
    s.until("the hourglass's wait",
            lambda: s.word("ev_waiting") > 100, 60)
    open_menu_now(s)
    assert s.running_a_page() and not s.switch(THE_HOURGLASS_S_SWITCH)
    run_hardware(s.console, 90, ("b:2",))
    assert not s.byte("menu_open"), "B did not close the pause menu"
    s.until("the page going on",
            lambda: s.switch(THE_HOURGLASS_S_SWITCH), 600)
    s.until_control()
    assert s.cell() == ABOVE_THE_HOURGLASS


# --- the two settings for a battle ----------------------------------------------
#
# `Enemy HP` and `Invincible`, under `Settings` with the tint, the timer and
# the weather, `[OFF]` until A turns them on —taro's, on 2026-12-20: see
# `tasks/the-enemies-hp-as-a-switch-of-the-debug-screen.md` in
# the-advocate-work, and debug_switches.s in the runtime—. On the `lint-debug`
# cartridge, the one with the debug screen and the arena, whose
# Warden calls the Drake, which both attacks and throws Flame Field, a skill
# against the whole party —`test_the_drake_chooses_by_rating`—.

WARDEN = 5


def test_enemy_hp_and_invincible_from_settings():
    """A on `Enemy HP` and `Invincible` turns them on; in the Warden's
    battle the target window writes the Drake's HP after its name, and
    neither the Drake's attacks nor its Flame Field take a point from the
    party: an attack misses, the skill fails. Tried seed by seed until the
    Drake has done both."""
    from battle import (Fight, talk as arena_talk, to_the_arena,
                        until_it_happens, until_the_battle)
    s = boot(SNES9X, on=LINT, msu=True)
    to_the_arena(s)
    c = s.console
    step(c, "start", "left", "a", "down", "down", "down", "a", "down", "a")
    golden("debug-screen-settings-on", c.image(), SNES9X)
    assert state(s)[0] == (s.symbol("DBG_ON_ENEMY_HP")
                           | s.symbol("DBG_ON_INVINCIBLE"))
    step(c, "b")
    run_hardware(c, 90, ("b:2",))
    assert not s.byte("menu_open")
    arena_talk(s, WARDEN)
    until_the_battle(s)
    f = Fight(s)
    f.wait("COMMAND")
    g = s.symbol("BA_PARTY_MAX")
    # The first actor's attack: its target window, the Drake's HP after
    # its name.
    for _ in range(5):
        f.play_frames("up")
    f.play_frames()
    for _ in range(400):
        if f.mode() == "TARGET":
            break
        c.run(1)
    c.run(SETTLE)
    golden("battle-target-enemy-hp", c.image(), SNES9X)
    f.play_frames("b")
    f.wait("COMMAND")

    def play():
        kinds = set()
        for _ in range(5):
            if f.mode() != "COMMAND":
                break
            alive = [k for k in range(g)
                     if k < f.byte("BA_NACTORS") and f.combatant_hp(k)]
            party = f.hps()[:g]
            turn = f.play_turn([("defend",)] * len(alive))
            for a in turn:
                if a.who == g:
                    kinds.add(a.kind)
                    if a.kind == "ATTACK":
                        assert a.damage is None, a
            assert f.hps()[:g] == party, (
                "the party lost HP while Invincible: %s to %s"
                % (party, f.hps()[:g]))
        return kinds
    kinds, _ = until_it_happens(s, play, lambda k: {"ATTACK", "SKILL"} <= k)
    assert {"ATTACK", "SKILL"} <= kinds


# --- what Select is ------------------------------------------------------------
#
# `Select is Shift`, the last of `Settings`: `[ON]`, a page that waits for
# RM2k's Shift gets it from Select, as in a clean build; `[OFF]`, Select is
# phasing. taro's, on 2026-12-23: see
# `tasks/select-is-shift-or-phasing-in-a-debug-build.md` in
# the-advocate-work, and phasing.s in the runtime. `lint-debug` is the
# cartridge with phasing, and starts with it, as a project that says nothing.
# The tester's `key-held-shift` reads every key held into variable 88, over
# and over.

HELD_KEYS = 88
SHIFT = 7


def turn_select(s, name):
    """START, `Settings`, down to `Select is Shift` and A; `name` its
    golden. And back to the map."""
    c = s.console
    step(c, "start")
    if byte(s, "DBG_PAGE") != s.symbol("DBG_PAGES"):    # it opens where it was left
        step(c, "left")
    step(c, "a", *["down"] * 5, "a")
    golden(name, c.image(), s.core)
    step(c, "b")
    run_hardware(c, 90, ("b:2",))
    assert not s.byte("menu_open")


def select_gives(s):
    """What a page reads with Select held, and whether it left the hero
    phasing."""
    s.run(10, holding=("select",))
    value = s.variable(HELD_KEYS)
    s.run(10)
    assert s.variable(HELD_KEYS) == 0
    return value, s.byte("phasing")


def test_select_is_shift_or_phasing_and_never_both(core):
    from play import boot, run_case
    s = boot(core, on="lint-debug", msu=True)
    s.press("select")
    assert s.byte("phasing") == 1, "Select does not start as phasing"
    # Turned with the hero phasing: he is not left so, with no key to stop it.
    turn_select(s, "debug-screen-select-is-shift")
    assert s.byte("phasing") == 0, "Select is Shift and the hero still phases"
    run_case(s, "key-held-shift")
    s.run(10)
    assert select_gives(s) == (SHIFT, 0)
    # And back, over the page that reads the keys.
    turn_select(s, "debug-screen-select-is-phasing")
    assert select_gives(s) == (0, 1)
    assert select_gives(s) == (0, 0), "Select again does not stop it"
