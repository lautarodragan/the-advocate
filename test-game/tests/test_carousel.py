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
  skips, saying how to get it;
* and what it looks like, the spinners facing up or down, with the queue
  empty.

**Measured** before the fix, at the-advocate `da5076d5`: on snes9x and
bsnes, 39 of 120 frames ended the map's uploads past line 253 —every
turn's first vblank, with five of its poses, on line 4 or 7 of the
screen, 266 or 269 as the probe counts them, and its second on 254 to
256—, and the audit counted 192 or 352 VRAM writes lost on 20 frames,
every turn's first.

What it does not cover: the console's own timing and an FX Pak's hooks,
only the emulators'; a window's line in the same vblank, which
`test_terrace.py` and `test_grove.py` measure; and a camera that moves,
whose map strips would go up beside the panorama's.
"""

import os

import pytest

from rm2k_snes_harness import ACCURATE, AUDIT, Session, golden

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


@pytest.mark.skipif(not os.path.exists(AUDIT),
                    reason="no bsnes with the display-access audit at %s: "
                    "build it as the CI workflow does —bsnes at its pin with "
                    "both patches of rm2k-snes/harness/cores/— and point AUDIT_CORE "
                    "at it" % AUDIT)
def test_nothing_reaches_the_screen_while_it_is_drawn():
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
                   lambda: (not sess.byte("vq_n")) == empty, 4 * TURN)
    golden("carousel", sess.image(), core)
