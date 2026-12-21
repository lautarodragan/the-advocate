"""The map's uploads inside the vblank when poses and a panorama's strips
fall on the same one: the carousel, map 85, on the `test-vblank`
cartridge.

The Way's E1Map1 showed it (2026-12-11, the task
`a-vblank-s-poses-can-push-a-panorama-strip-past-it` in the tasks
repository): every twelve frames the river's ripples queued five poses at
once, each with its slot's zeroing, and `vram_drain` ran them to line 257
to 261; the panorama's row `pano_vblank` uploaded after them landed on the
screen's lines, where VRAM ignores a write, and a band of the wrong
panorama stayed until the camera went over it again. Mesen2 drew it; the
console would too. `vram_drain` counted poses, `VQ_PER_FRAME`, and a pose
can cost three times another.

**The scene**: a sky that is all panorama, `Panorama/Quilt.png`, 640x480
—too big for the 64x32 ring, so `pano_vblank` uploads a row and a column
of its tilemap as they come into view— scrolling eight pixels a frame on
both axes, so there is one of each in every vblank; and eight characters
of `CharSet/Pinwheel.png` spinning in step every six frames, a whole
24x32 block facing up or down and a dot facing sideways, so each of their
turns queues seven
poses that draw a whole slot or zero all but one of its tiles, the
heaviest a pose can be. The hero stands among them. The guide's
"Carousel" leaves them there; the probe cartridge's case `carousel` is
the same teleport.

**What it asks**:

* on `test-vblank`, built with `--vblank-probe`, every frame for
  `FRAMES`: that the map's uploads —the panorama's strips, the map's, the
  poses— ended on or before `VBLANK_WRITES_END`, the probe's
  `VBLANK_MAP_LINE`, which leaves the rest of `flush_video` its lines
  inside the vblank; and that the queue empties between two turns, so no
  pose waits for good. On snes9x and bsnes;
* on bsnes's accurate PPU with the display-access audit: no VRAM, CGRAM
  or OAM access lands while the screen is drawn. Without that core it
  fails, saying how to get it;
* and what it looks like, the spinners facing up or down, with the queue
  empty.

**Measured** before the fix, at the-advocate `da5076d5`: on snes9x and
bsnes, 39 of 120 frames ended the map's uploads past line 253 —every
turn's first vblank, with five of its poses, on line 4 or 7 of the
screen, 266 or 269 as the probe counts them, and its second on 254 to
256—, and the audit counted 192 or 352 VRAM writes lost on 20 frames,
every turn's first.

And, since 2026-12-20, that the panorama's ring holds the panorama: with a
row and a column in every vblank, the two cross at one cell each time,
and `pano_tick` built the row before the column, for the columns the ring
held before their step, so at the new column's slot it had the panorama's
column that just left; `pano_vblank` uploaded it after the column, over
its right cell, and a staircase of wrong cells stayed until the ring came
round again. taro saw it in Vampires Dawn's map 66 (the task
`a-diagonal-of-wrong-tiles-crosses-the-first-background-layer`). Red
before the fix, at the-advocate `cb9c33a0`: 31 wrong cells after `FRAMES`,
one a row of the ring, a step to the right each.

What it does not cover: the console's own timing and an FX Pak's hooks,
only the emulators'; a window's line in the same vblank, which
`test_terrace.py` and `test_grove.py` measure; and a camera that moves,
whose map strips would go up beside the panorama's.
"""

from rm2k_snes_harness import ACCURATE, AUDIT, SNES9X, Session, golden, require

from battle import in_the_rom, in_the_wram

CAROUSEL = 85
PROBE = "test-vblank"
FRAMES = 120
# Frames between two turns of the spinners, at `double`.
TURN = 6


def arrive(sess):
    sess.until("on the carousel",
               lambda: sess.map_() == CAROUSEL and not sess.byte("fade"), 600)


def test_the_map_s_uploads_end_inside_the_vblank(core):
    sess = Session(core, case="carousel", on=PROBE)
    arrive(sess)
    end = sess.symbol("VBLANK_WRITES_END")
    ended, waiting = [], []
    for _ in range(FRAMES):
        sess.console.write_ram(sess._ram("VBLANK_MAP_LINE"), [0, 0])
        sess.console.run(1)
        ended.append(sess.word("VBLANK_MAP_LINE"))
        waiting.append(sess.byte("vq_n"))
    assert max(waiting) > 0, "no pose was ever queued: do they spin?"
    late = [(f, line) for f, line in enumerate(ended) if line > end]
    assert not late, (
        "on %d of %d frames the map's uploads ended past line %d, the first "
        "on frame %d, on %d (262 and on are the screen's lines)"
        % (len(late), FRAMES, end, late[0][0], late[0][1]))
    stuck = [f for f in range(FRAMES - TURN)
             if all(waiting[f + k] for k in range(TURN + 1))]
    assert not stuck, ("the queue did not empty between two turns, from "
                       "frame %d: a pose waits for good" % stuck[0])


def test_nothing_reaches_the_screen_while_it_is_drawn():
    require(AUDIT)
    sess = Session(AUDIT, case="carousel", on=PROBE, options=ACCURATE)
    arrive(sess)
    sess.console.watch_the_display()
    sess.console.run(FRAMES)
    seen = sess.console.display_accesses
    assert not seen, (
        "on %d frames the accurate PPU refused or misplaced an access "
        "because the screen was being drawn, which the console loses: the "
        "first, %r" % (len(seen), seen[0]))


def test_what_it_looks_like(core):
    sess = Session(core, case="carousel", on=PROBE)
    arrive(sess)
    # Past a few turns, to one that leaves the spinners facing up or down,
    # whole blocks, once its queue is empty: they turn sideways and back.
    sess.console.run(3 * TURN)
    for what, empty in (("empty", True), ("a turn", False), ("empty", True)):
        sess.until("the queue " + what,
                   lambda: (not sess.byte("vq_n")) == empty, 4 * TURN,
                   seen=True)
    golden("carousel", sess.image(), core)


# The fields of a `pano_table` record this reads: see `PT_*` in pano.s.
PT_CELLS, PT_TILEMAP, PT_VRAM_MAP = 24, 28, 44


def wrong_ring_cells(sess):
    """The cells of the panorama's ring in VRAM that are not the
    panorama's cell they stand for, as `(column, row)` in lines of the
    running position. The ring holds the 64 columns and 32 rows from
    `PANO_WX`, a line in slot `line mod 64` across and `line mod 32` down,
    and each is the panorama's tilemap word at `line mod` its cells, which
    `pano_column` and `pano_row` copy as they are. The column and the row
    still waiting for the vblank —`PANO_COLV`, `PANO_ROWV`— are left out:
    they are not up yet."""
    with open(sess.cartridge.rom, "rb") as file:
        rom = file.read()
    record = in_the_rom(sess.symbol("pano_table") + sess.word("PANO_ENT"))

    def word(at):
        return rom[record + at] | (rom[record + at + 1] << 8)

    cols, rows = word(PT_CELLS), word(PT_CELLS + 2)
    tilemap = word(PT_TILEMAP) | (rom[record + PT_TILEMAP + 2] << 16)
    vram_map = word(PT_VRAM_MAP)
    size = 2 * cols * rows
    if tilemap >> 17 == 0x7E >> 1:
        cells = bytes(sess.console.ram(in_the_wram(tilemap), size))
    else:
        cells = rom[in_the_rom(tilemap):in_the_rom(tilemap) + size]
    ring = sess.console.vram(vram_map, 2048)

    def slot(column, row):
        return (column & 31) + (0x400 if column & 32 else 0) + (row & 31) * 32

    first_col = sess.word("PANO_WX")
    first_row = sess.console.ram(sess._ram("PANO_WX") + 2, 2)
    first_row = first_row[0] | (first_row[1] << 8)
    pending_col = pending_row = None
    if sess.word("PANO_COLV"):
        at = sess.word("PANO_COLV") - vram_map
        pending_col = (at & 31) + (32 if at & 0x400 else 0)
    if sess.word("PANO_ROWV"):
        pending_row = ((sess.word("PANO_ROWV") - vram_map) >> 5) & 31
    wrong = []
    for i in range(64):
        column = first_col + i
        if column & 63 == pending_col:
            continue
        for j in range(32):
            row = first_row + j
            if row & 31 == pending_row:
                continue
            at = 2 * ((row % rows) * cols + column % cols)
            if ring[slot(column, row)] != cells[at] | (cells[at + 1] << 8):
                wrong.append((column, row))
    return wrong


def test_the_panorama_s_ring_holds_the_panorama():
    """On snes9x alone: bsnes's libretro core exposes no VRAM, which is
    what this reads (`test_camera.py` says the same)."""
    sess = Session(require(SNES9X), case="carousel", on=PROBE)
    arrive(sess)
    sess.console.run(FRAMES)
    wrong = wrong_ring_cells(sess)
    assert not wrong, (
        "%d cells of the panorama's ring are another cell of it, the first "
        "ones, as (column, row) in lines: %s" % (len(wrong), wrong[:6]))
