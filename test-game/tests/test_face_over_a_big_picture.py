"""A box with a face over a big picture: the cases
`face-over-a-big-picture-top` and `-bottom`, on the meadow.

The face's fifteen colours go in one of the background's palettes on the
window's lines alone, by HDMA —`message_face.s`—, and the lines after the
face put back what that palette had. Under a big picture that is the
picture's colours and not the map's. `Sunrise`, RM2k's whole screen, is a
ramp from the top to the bottom, so what is off the box is looked at below
it, with the box at the top, and above it, with the box at the bottom: the
colours the last lines put back are the ones the next frame starts with.

Seen red with the tools before, on both. Seen first on Unterwegs in
Düsterburg's map 99 and on Ib's toy box, map 92.

What nobody checks: a picture that fades or changes its tone with the box
open, whose colours are put back as they were when it opened.
"""

import pytest

from rm2k_snes_harness import MESSAGE_SHOWN
from rm2k_snes_harness.retro import fifteen_bits

from play import playing

# The screen's lines off the window's eighty.
OFF = {"top": range(80, 224), "bottom": range(0, 144)}


def rows(sess, lines):
    pixels = list(fifteen_bits(sess.image()))
    width = len(pixels) // 224
    return [pixels[y * width:(y + 1) * width] for y in lines]


@pytest.mark.parametrize("where", ["top", "bottom"])
def test_the_picture_keeps_its_colours_beside_the_box(core, where):
    sess = playing(core, "face-over-a-big-picture-" + where)
    sess.until("the picture up", lambda: sess.byte("BIG_FLAGS") & 1, 300)
    sess.run(20)
    want = rows(sess, OFF[where])
    assert len({p for row in want for p in row}) > 10, "no picture is up"
    sess.until("the box up", lambda: sess.byte("msg_open")
               and sess.byte("msg_state") == MESSAGE_SHOWN
               and not sess.byte("msg_upload"), 600)
    sess.run(30)
    assert sess.byte("MSG_FACE_DRAW"), "the box has no face"
    got = rows(sess, OFF[where])
    wrong = [y for y, a, b in zip(OFF[where], want, got) if a != b]
    assert not wrong, "%d lines in other colours, from line %d" % (
        len(wrong), wrong[0])
