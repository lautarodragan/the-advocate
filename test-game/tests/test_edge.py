"""A window that opens in the vblank's last instants does not write colours
where nobody asked: the HDMA is turned on only with a whole line left.

The window's channels are set up at the top of the frame, and one turned on
a moment later runs that frame from where its table ended in the frame
before: past it, whatever the ROM has there read as a table. A face's
channel writes CGRAM, so what it wrote stayed, for good if it is the map's.
`flush_video` asked `HVBJOY` whether the vblank still lasted and then wrote
`HDMAEN`, and between one and the other line 261 can end. Seen by Chajá on
2026-12-19 in Unterwegs in Düsterburg, whose first map lost a green after a
message with a face, one walk of two: see
`tasks/unterwegs-in-dusterburg-purple-specks-on-the-first-map.md` in the
tasks repository. Since then `hdma_on`, in `runtime/vblank.s`, asks the line.

**The scene**, on the `test-vblank` cartridge: the case `face-sides`, its
first box, with a face on the left. The probe's `VBLANK_EDGE` makes every
vblank an opening there: it turns the HDMA off, waits for line 261 and a
loop of so many turns more, and lets `flush_video` turn it on. From one turn
to as many as take the line to its end and past it, some frames each: what
the loop starts on is not exact, so the same turns fall on more than one
cycle.

**What it asks**: that the box looks afterwards as it did before, the arrow
on or off. The window's own colours are among the ones written over, in both
cores, and nothing uploads them again.

**Red before the fix**, with the probe alone, in both cores: from 18 turns on
in one and 19 in the other.

What it does not cover: the same write from a band's picture with no box
and from the game's own windows, which go through the same `hdma_on`.
"""

from rm2k_snes_harness import MESSAGE_SHOWN, Session

PROBE = "test-vblank"
# The line is 1364 master cycles, a turn some forty, and the loop starts up
# to a third of a line in.
TURNS = range(1, 41)
FRAMES = 8
# The arrow's two halves, with room.
BLINK = 70
# The box, at the bottom of the screen: over it the clearing's grass moves.
WINDOW = (0, 144, 256, 224)


def box(sess):
    return sess.image().crop(WINDOW)


def looks(sess):
    """Every look of the box while its arrow goes on and off."""
    seen = []
    for _ in range(BLINK):
        sess.console.run(1)
        image = box(sess)
        if image not in seen:
            seen.append(image)
    return seen


def test_a_window_that_opens_at_the_vblank_s_end_loses_no_colour(core):
    sess = Session(core, case="face-sides", on=PROBE)
    sess.until("the first box whole on screen",
               lambda: sess.byte("msg_open")
               and sess.byte("msg_state") == MESSAGE_SHOWN
               and not sess.byte("msg_upload"), 900)
    for _ in range(10):
        sess.advance()
    before = looks(sess)
    assert len(before) <= 2, (
        "the box shows %d looks, more than its arrow on and off"
        % len(before))
    for turns in TURNS:
        sess.put_word("VBLANK_EDGE", turns)
        sess.console.run(FRAMES)
        sess.put_word("VBLANK_EDGE", 0)
        # One to turn it on in time, and one to draw it.
        sess.console.run(2)
        assert box(sess) in before, (
            "with the HDMA turned on %d turns into line 261, the box is not "
            "what it was: a channel ran from where its table ended" % turns)


# More turns than line 261 has room for: `hdma_on` finds the vblank over.
PAST_THE_END = 60
HELD = 6


def opened(sess):
    for _ in range(900):
        sess.console.run(1)
        if sess.byte("msg_open"):
            return
    raise AssertionError("no box opened")


def frames(sess, n):
    """The box now, and after each of the next `n` frames."""
    seen = [box(sess)]
    for _ in range(n):
        sess.console.run(1)
        seen.append(box(sess))
    return seen


def test_a_box_waits_for_its_window_to_be_typed(core):
    """A box whose window did not come up in the vblank it opened in types
    nothing until it does: from the window's first frame on, it is the box
    that opened in time.

    Here every vblank with the window open ends past its last line for some
    frames, and then none does. Without the wait the letters go on
    meanwhile, and the window comes up with them already in it, where RM2k's
    opens empty: on bsnes `test_boxes_around_screens.py` had it on one run
    of three, by the phase the vblank's work started on (2026-12-24)."""
    sess = Session(core, case="face-sides", on=PROBE)
    opened(sess)
    in_time = frames(sess, FRAMES)
    assert in_time[0] != in_time[-1], "nothing was typed in these frames"

    sess = Session(core, case="face-sides", on=PROBE)
    sess.put_word("VBLANK_EDGE", PAST_THE_END)
    opened(sess)
    sess.console.run(HELD)
    assert box(sess) != in_time[0], "the window came up all the same"
    sess.put_word("VBLANK_EDGE", 0)
    # The next vblank turns it on, or the one after if this one's had begun.
    for _ in range(2):
        sess.console.run(1)
        if box(sess) == in_time[0]:
            break
    late = frames(sess, FRAMES)
    for k, (a, b) in enumerate(zip(in_time, late)):
        assert a == b, (
            "frame %d of the window is not the one of the box that opened "
            "in time" % k)
