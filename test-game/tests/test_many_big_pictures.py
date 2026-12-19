"""A big picture whose number passes a byte.

The album, map 562, has an event that would show the curtain, a screen of
one colour, at 258 heights, each an entry of the cartridge's table of big
pictures, and then one that shows the parchment on arrival, which comes after
all of them.
It goes under the chart, and comes back when the chart goes.

Until 2026-12-19 the bytecode named a big picture with a byte and the
converter stopped at a cartridge with more than 255, which Unterwegs in
Düsterburg has. In snes9x and in bsnes.
"""

from rm2k_snes_harness import golden

from play import boot, go_to

ALBUM = 562
STEP = 3071


def at_step(sess, step):
    sess.until("step %d" % step, lambda: sess.variable(STEP) == step, 900,
               seen=True)


def test_one_past_the_byte_is_shown_and_comes_back(core):
    sess = boot(core)
    go_to(sess, "Album")
    sess.until("the album", lambda: sess.map_() == ALBUM, 900)
    at_step(sess, 1)
    parchment = sess.word("BIG_IMG")
    assert parchment > 255, "the parchment is number %d" % parchment
    shown = sess.image().convert("RGB")
    golden("big-past-a-byte", shown, core)
    at_step(sess, 2)
    assert sess.word("BIG_IMG") != parchment
    assert sess.image().convert("RGB").tobytes() != shown.tobytes()
    at_step(sess, 3)
    assert sess.word("BIG_IMG") == parchment
    assert sess.image().convert("RGB").tobytes() == shown.tobytes()
    at_step(sess, 4)
    assert sess.word("BIG_IMG") == sess.symbol("BIG_NONE")
