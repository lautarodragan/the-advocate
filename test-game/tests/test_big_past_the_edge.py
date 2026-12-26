"""A big picture moved up or down past the screen: what goes by its edge is
nothing, as in RM2k, however far it goes.

The layer's tilemap goes round every 256 lines, or every 512 for a picture
taller than that, and until 2026-12-26 the picture went round with it: one
that slid down out of the screen came in again at the top —Unterwegs in
Düsterburg's first scene—. See `big_picture_rows.s` in the runtime.

The cases are the gallery's (map 30): each a page of its director, whose
moves are written beside each here. Each is read as the console's own: at
every tick, the line of the picture that each line of the screen shows is the
scroll and it, and a line shows **always the same**, wherever it is on the
screen; the ones past the picture, black. That needs no drawing to compare
against, and says so of every tick of every move; the goldens are of a few of
them, for what it does not look at.
"""

import pytest

from rm2k_snes_harness import golden, retro

from arrival import arrived, at

GALLERY = 30
WIDTH, HEIGHT = 256, 224
# How long after a tick its scroll is on the screen, in ticks: the vblank
# that ends it writes it, and the screen drawn after that shows it.
LATE = 1

# The case, the lines of the screen its picture takes where it is shown —the
# first, and the one past the last—, the columns looked at, and how far down
# and up the moves scroll it.
CASES = (
    # `Satchel`, 320x240, with `Caption` over it: down to y 500 in three seconds,
    # 354 lines, back in one, up to -200 in two, back at once, and up and
    # to the right to (260, 20) in one, with waves: those do not keep a
    # picture's lines, and are the goldens'.
    # `Caption`, a small picture, stays where it is all along, so its columns
    # are left to the goldens. It is shown as page 2 does: another small one,
    # or this one another way, would change the map's palettes, and the
    # goldens of `test_gallery.py`.
    ("big-picture-away", (0, 224), (0, 56), (-354, 299)),
    # `Scroll`, 320x400, in a layer of 64 rows: down to y 600 in three
    # seconds, up to -400 in five and back in one.
    ("big-picture-away-tall", (-47, 326), (0, 256), (-420, 513)),
    # `Static`, 320x240, in the upper half of VRAM with its texture for the
    # zoom coming up in the lower one: down to y 400 in two seconds and back
    # in one.
    ("big-picture-away-zoom", (0, 224), (0, 256), (-261, 0)),
)


def scroll(sess):
    """How far the layer went, in lines: down is negative."""
    y = sess.word("BIG_Y")
    return y - 0x10000 if y >= 0x8000 else y


def up(sess):
    return bool(sess.byte("BIG_FLAGS") & sess.symbol("BIG_ON"))


@pytest.mark.parametrize("case,takes,columns,reach", CASES,
                         ids=[c[0] for c in CASES])
def test_each_line_is_the_picture_s(core, case, takes, columns, reach):
    sess = arrived(core, case, GALLERY)
    sess.until("the picture up", lambda: up(sess), 120)
    blank = bytes(3 * (columns[1] - columns[0]))
    scrolls, seen, screens = [], {}, 0
    while up(sess) and not sess.word("BIG_X"):
        scrolls.append(scroll(sess))
        sess.advance()
        if len(scrolls) <= LATE:
            continue
        data = bytes(v for p in retro.fifteen_bits(sess.image()) for v in p)
        shown = [data[3 * (WIDTH * y + columns[0]):3 * (WIDTH * y + columns[1])]
                 for y in range(HEIGHT)]
        if all(line == blank for line in shown):
            continue                # nothing of it left, or a black frame
        screens += 1
        for y, line in enumerate(shown):
            k = y + scrolls[-LATE]
            where = "line %d of the screen, at tick %d, scrolled %d" % (
                y, sess.tick, scrolls[-LATE])
            if takes[0] <= k < takes[1]:
                assert seen.setdefault(k, line) == line, (
                    where + ": not the picture's line %d" % k)
            else:
                assert line == blank, where + ": past the picture, and drawn"
    assert (min(scrolls), max(scrolls)) == reach, "the moves of the case"
    assert screens > 100, "%d screens with something drawn" % screens
    assert len(seen) == takes[1] - takes[0], "lines of the picture seen"


# The ticks, from the arrival, of the goldens.
GOLDENS = (
    # Half out at the bottom; two thirds back; half out at the top; and up,
    # to the right and waving.
    ("big-picture-away", (90, 235, 340, 480)),
)


@pytest.mark.parametrize("case,ticks", GOLDENS, ids=[c[0] for c in GOLDENS])
def test_with_the_small_picture_over_it(core, case, ticks):
    sess = arrived(core, case, GALLERY)
    for tick in ticks:
        at(sess, tick)
        assert up(sess), "the picture is not up at tick %d" % tick
        golden("%s-%d" % (case, tick), sess.image(), core)
