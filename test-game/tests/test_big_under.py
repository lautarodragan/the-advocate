"""Two big pictures, the top one erased: the case `big-under`, on the
meadow.

`Picture/Curtain` and `Picture/Drape` are RM2k's whole screen of one colour
each, so the console shows them as big pictures, on BG1 with the map
hidden, and only one at a time. RM2k draws a higher number over a lower
one, so with the curtain as picture 1 and the drape as picture 2 only the
drape is seen; when it goes, the curtain is seen again. The console
remembers the big picture under the one shown —one level, its image and
its tone— and shows it again when the top one is erased: see `big_show`
and `big_erase` in the runtime's `big_picture.s`. It is Desert Nightmare's
notes and maps, picture 17, over its menu's burning face, picture 6: the
note taken down left the menu's windows over the room.

The case does it both ways: the curtain shown and the drape over it, and
the drape shown and the curtain after it, which goes under it unseen. Each
time the drape is erased, then the curtain, and the meadow comes back.

Seen red with the tools before the change: with the drape erased, the
meadow came back instead of the curtain.
"""

from play import playing

# The two colours, on the console's 15 bits: the PNGs' own, multiples of 8.
CURTAIN = (72, 24, 64)
DRAPE = (24, 96, 88)
# How much of the screen has to be the picture while it is up.
UP = 0.9
# The case waits a second between steps; a step is looked for within two.
STEP = 120


def share(sess, colour):
    pixels = sess.image().convert("RGB").get_flattened_data()
    near = sum(1 for p in pixels
               if all(abs(a - b) <= 8 for a, b in zip(p, colour)))
    return near / len(pixels)


def lit(sess):
    pixels = sess.image().convert("RGB").get_flattened_data()
    return sum(1 for p in pixels if max(p) > 24) / len(pixels)


def shown(sess, what, colour):
    sess.until(what, lambda: share(sess, colour) >= UP, STEP, seen=True)


def meadow(sess, what):
    sess.until(what, lambda: (share(sess, CURTAIN) < 0.01
                              and share(sess, DRAPE) < 0.01
                              and lit(sess) >= UP), STEP, seen=True)


def test_the_big_picture_under_comes_back_when_the_top_one_goes(core):
    sess = playing(core, "big-under", seen=True)
    shown(sess, "the curtain, picture 1", CURTAIN)
    shown(sess, "the drape, picture 2, over the curtain", DRAPE)
    shown(sess, "the curtain again, with the drape erased", CURTAIN)
    meadow(sess, "the meadow, with the curtain erased too")
    shown(sess, "the drape, picture 2", DRAPE)
    # The curtain is shown now, under the drape: it is not seen.
    for _ in range(30):
        sess.advance()
    assert share(sess, DRAPE) >= UP, (
        "the curtain, picture 1, was shown over the drape, picture 2")
    shown(sess, "the curtain, shown under the drape, with the drape erased",
          CURTAIN)
    meadow(sess, "the meadow, with both erased")
    sess.until("the case over", sess.has_control, 600)
