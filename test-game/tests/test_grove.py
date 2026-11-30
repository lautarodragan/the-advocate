"""The heaviest vblank a message window has given us, in one scene: a box
without its window over the layer above, under a sepia tint, over water
that animates, with the arrow waiting at every box. The grove, map 43.

It keeps a case of A Blurred Line's: its memory —maps 5 and 6 under the
sepia map 4 leaves—, whose window writes ran past the vblank's end on the
console on 2026-11-15 and were green in every golden: map 5's palettes
broken until the map changed, halves of letters missing. See the tasks
`a-transparent-message-keeps-the-layer-above` and
`the-test-game-s-vblank-probe-as-heavy-as-abl-s-memory` in
the-advocate-work. That game's `test-vblank` cartridge measured it until
this one was shown as heavy: red on the runtime before the fix, as that
one was.

**Why it is heavy.** On a line of a box without its window the vblank
carries, after the line's 1920 bytes, the layer above read under the next
line, its tiles under the letters composed into the window's cells, the
per-line tables and the arrow's colours; and before them, every vblank,
the ChipSet's animated water. The tint puts the text's colours in a
palette of their own, a copy of the layer's, which is what lets the
letters go over the crowns untinted.

**The scene**: a strip of grass along the top, where the hero stands and
two walkers go back and forth, and a pond under a canopy of round crowns
set as a chessboard of 2x2 blocks, so that every line of a box at the
bottom or in the middle of the screen has letters over the crowns and over
the water between them. A parallel page of the map tints the screen sepia
at once —`TintScreen` (100, 60, 0), saturation 0, the memory's—, and
shows six boxes without their window: three at the bottom, of four, three
and four lines, and three in the middle, of four, three and one. The
guide's "Grove" leaves the hero there, and the probe cartridge's case
`grove` is the same teleport.

**What it asks**, on the `test-vblank` cartridge, built with
`--vblank-probe`, on snes9x and bsnes: that every frame's window writes
—VRAM, CGRAM and the HDMA's tables, `VBLANK_WRITES_LINE`— end `MARGIN`
lines before the vblank's last, as A Blurred Line's test did, and that no
line had to wait for the ceiling's forced blank. And what it looks like:
the first box at the bottom and the first in the middle, the letters over
the crowns in the text's colours and the crowns, the water and the
walkers in sepia.

**Red before the fix**: built against the-advocate's `ce69b86f`, the
parent of the fix `7f2a0ae2`, the window's writes ended on the screen's
lines 2 to 7 on 20 frames of the scene, on snes9x and bsnes —A Blurred
Line's memory, 62 frames on lines 0 to 7, over 34 boxes to these six—;
the task above says how it was built.

**And with the vblank full**, a box does not wait forever for room in it.
The window's writes that hold a box —a line's 1920 bytes, `upload_line`,
and the layer above's steps, `msg_layer_steps`— start only while they
still fit, and past `WAIT_CEILING` vblanks (in `runtime/vblank.s`) they go
up under forced blank, wherever the beam is: a cost present on every
vblank before them held The Frozen World's map 6 forever on 2026-11-16
—the tasks `frozen-world-the-intro-stays-black-after-the-tint` and
`a-window-line-cannot-wait-forever`—. The probe's `VBLANK_STALL` makes
`flush_video` wait, before the window's work, until line 251,
`LAYER_ROWS_LATEST` + 1: the first on which neither a line of the box
(`LINE_LATEST`, 246) nor the layer's steps (250) find room, as a map whose
vblank is always full would leave them. It asks that the scene ends; that
a line never misses more than `WAIT_CEILING` vblanks, nor a layer step
with the box open; that the ceiling was used; and, on bsnes's accurate PPU
with the display-access audit, that the forced blank made every write
land. Until 2026-11-29 that was A Blurred Line's
`test_window_wait_ceiling.py`, on its memory, red without the ceiling: the
first box never opened.

What it does not cover: the console's timing, only the emulators', with
`MARGIN` lines for the difference; a camera that moves while a box is up
(the window then keeps the old look, see `message_layer.s`); and a tint
that changes while the boxes are typed; with the vblank full, a vblank
full **after** the window's writes —this only fills it before them— and
how the black lines look.
"""

import os

import pytest

from rm2k_snes_harness import ACCURATE, AUDIT, MESSAGE_SHOWN, Session, golden

GROVE = 43
BOXES = 6
PROBE = "test-vblank"

VBLANK_LAST = 261           # NTSC's last line
MARGIN = 3                  # `VBLANK_WRITES_END`'s, in runtime/far_ram.s
STALL = 251                 # `LAYER_ROWS_LATEST` + 1, in runtime/message_pace.s
CEILING = 2                 # `WAIT_CEILING`, in runtime/vblank.s
TICKS = 6000                # the scene ends in some 1500 with A on every box


def play(sess, at_each_box=lambda k: None):
    """From the case to the end of the scene: each box waited for whole on
    screen, given a few ticks, `at_each_box(k)` and an A."""
    sess.until("on the grove", lambda: sess.map_() == GROVE, 600)
    for k in range(BOXES):
        sess.until("box %d whole on screen" % k,
                   lambda: sess.byte("msg_open")
                   and sess.byte("msg_state") == MESSAGE_SHOWN
                   and not sess.byte("msg_upload"), 600)
        # A few ticks more, so the window has finished opening and the
        # arrow is up.
        for _ in range(30):
            sess.advance()
        at_each_box(k)
        sess.press("a")
    sess.until("the boxes over", sess.has_control, 600)


def test_the_window_writes_end_inside_the_vblank_with_room_to_spare(core):
    sess = Session(core, case="grove", on=PROBE)
    # The probe's counters live in far RAM that the boot does not clear: a
    # difference, not a value.
    forced = sess.word("VBLANK_FORCED_N")
    ends = []
    run = sess.console.run

    def put(name, value):
        sess.console.write_ram(sess._ram(name), [value & 0xFF, value >> 8])

    def probed(frames=1, draw=True):
        for _ in range(frames):
            put("VBLANK_WRITES_LINE", 0)
            run(1, draw=draw)
            if sess.map_() != GROVE:
                continue
            wrote = sess.word("VBLANK_WRITES_LINE")
            if wrote:
                ends.append(wrote)

    sess.console.run = probed
    play(sess)

    assert ends, "no frame wrote anything: is the probe on?"
    past = [line - VBLANK_LAST - 1 for line in ends if line > VBLANK_LAST]
    assert not past, (
        "%d frames wrote VRAM, CGRAM or the HDMA's tables on the screen's "
        "lines, which the console loses or misplaces: as far as line %d"
        % (len(past), max(past)))
    worst = max(ends)
    assert worst <= VBLANK_LAST - MARGIN, (
        "a window write ended on line %d, past %d: fewer than %d lines to "
        "spare" % (worst, VBLANK_LAST - MARGIN, MARGIN))
    assert (sess.word("VBLANK_FORCED_N") - forced) & 0xFFFF == 0, (
        "the ceiling put the screen in forced blank: a line waited %d "
        "vblanks" % sess.symbol("WAIT_CEILING"))


def stalled(sess):
    """The scene with its vblank full, to its end, A pressed whenever a box
    is up —each line takes vblanks more, so not on fixed ticks—: what each
    frame left."""
    sess.put_word("VBLANK_STALL", STALL)
    seen = {"waited": 0, "layer": 0, "forced": 0}
    run = sess.console.run

    def measured(frames=1, draw=True):
        for _ in range(frames):
            before = sess.word("VBLANK_FORCED_N")
            run(1, draw=draw)
            if sess.word("VBLANK_FORCED_N") != before:
                seen["forced"] += 1
            if sess.byte("msg_upload"):
                seen["waited"] = max(seen["waited"], sess.byte("msg_waited"))
            if sess.byte("msg_open"):
                seen["layer"] = max(seen["layer"], sess.byte("LAYER_LATE"))

    sess.console.run = measured
    sess.until("on the grove", lambda: sess.map_() == GROVE, 600)
    boxes = 0
    for _ in range(TICKS):
        if sess.box_up():
            boxes += 1
            sess.press("a")
        elif boxes == BOXES and not sess.byte("msg_open"):
            # A parallel page holds no control: the boxes are counted.
            break
        else:
            sess.advance()
    else:
        raise AssertionError(
            "the scene did not end with the vblank full: %d boxes, msg_state "
            "%d, msg_upload %d, msg_waited %d" % (
                boxes, sess.byte("msg_state"), sess.byte("msg_upload"),
                sess.byte("msg_waited")))
    assert seen["forced"], "no vblank went into forced blank: did it stall?"
    assert seen["waited"] <= CEILING, (
        "a line missed %d vblanks in a row, past the ceiling's %d"
        % (seen["waited"], CEILING))
    assert seen["layer"] <= CEILING, (
        "a step of the layer above held the box %d vblanks in a row, past "
        "the ceiling's %d" % (seen["layer"], CEILING))
    return seen


def test_a_box_with_the_vblank_full_goes_up_past_the_ceiling(core):
    stalled(Session(core, case="grove", on=PROBE))


@pytest.mark.skipif(not os.path.exists(AUDIT),
                    reason="no bsnes with the display-access audit at %s: "
                    "build it as the CI workflow does —bsnes at its pin with "
                    "both patches of rm2k-snes/harness/cores/— and point AUDIT_CORE "
                    "at it" % AUDIT)
def test_the_forced_blank_lands_every_write():
    sess = Session(AUDIT, case="grove", on=PROBE, options=ACCURATE)
    sess.console.watch_the_display()
    stalled(sess)
    seen = sess.console.display_accesses
    assert not seen, (
        "on %d frames the PPU refused or misplaced an access because the "
        "screen was being drawn: the forced blank did not cover the "
        "window's writes. The first: %r" % (len(seen), seen[0]))


def test_what_it_looks_like(core):
    # The probe's cartridge: the `release` the game plays types colours
    # —the tester's `colours`—, and a cartridge whose boxes type colours
    # keeps the old look over the layer above, see `layer_text.rs` in
    # rm2k-snes-mapdata. The probe changes no pixel.
    sess = Session(core, case="grove", on=PROBE)
    shots = {0: "grove-bottom", 3: "grove-middle"}
    play(sess, lambda k: k in shots and golden(shots[k], sess.image(), core))
