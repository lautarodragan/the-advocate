"""A big picture with pieces over it: the case `pieces-over-a-picture`, on
the meadow.

The background layer holds one picture, so a common event whose big
pictures go under two numbers used to show none of them: its menu was an
invisible pause. Since 2026-12-18 one whose backdrop covers the screen and
stays still under the rest is drawn, in that one layer: what is always over
the backdrop is drawn into it when the cartridge is built, and the others
are **pieces**, the cells each covers with the backdrop's part in them,
which the console writes over the backdrop's. See `pieces.rs` in
rm2k-snes-convert and `big_piece` in the runtime's `big_picture.s`. It is
Ib's menu: a portrait, a rose and a picture an item held.

The satchel is common events 360, parallel, which shows it, and 361,
automatic, which waits for a key:

* `Satchel`, the backdrop, is picture 1 and `SatchelStrap`, always over it
  and tall enough to be a big one, picture 2;
* picture 3 is the rope or the spade, picture 4 the lantern and picture 5
  a flower over the strap. The rope's row and the lantern's, 43 of RM2k's
  pixels apart, share a row of cells on the console's screen, so both move
  to the grid.

It opens with the rope, the lantern and the flower. A key shows it again
over itself, with the spade and neither of the others: RM2k keeps the two
that are up, and the spade takes the rope's place. Another closes it and
opens it with the spade alone, and the last one closes it, with a box.

Seen red with the tools before the change: nothing is ever up.
"""

from rm2k_snes_harness import golden

from play import playing

STEP = 2643
OPEN = 2401
SETTLE = 4
LIMIT = 240
# The hardware frames a screen of three pieces may be black for as it opens:
# `big_load`'s and the pieces', in one tick. Three on both cores, and a
# margin.
BLACK_MAX = 6


def up(sess):
    return bool(sess.byte("BIG_FLAGS") & sess.symbol("BIG_ON"))


def opened(sess, step):
    sess.until("the satchel open, after %d key(s)" % step,
               lambda: (sess.variable(STEP) == step and sess.switch(OPEN)
                        and up(sess)), LIMIT)
    for _ in range(SETTLE):
        sess.advance()


def pixels(image):
    return list(image.convert("RGB").get_flattened_data())


def test_the_pieces_go_up_over_the_backdrop_and_in_each_others_place(core):
    sess = playing(core, "pieces-over-a-picture")
    opened(sess, 0)
    golden("pieces-rope-lantern-flower", sess.image(), core)
    sess.press("a")
    opened(sess, 1)
    golden("pieces-spade-in-the-ropes-place", sess.image(), core)
    sess.press("a")
    opened(sess, 2)
    golden("pieces-spade-alone", sess.image(), core)
    sess.press("b")
    sess.until("the box, with the satchel closed", sess.box_up, LIMIT,
               seen=True)
    assert not up(sess), "the satchel is still up under the box"
    golden("pieces-closed", sess.image(), core)
    sess.press("a")
    sess.until("the case over", sess.has_control, 600)


def test_the_screen_comes_on_with_every_piece_up(core):
    """The pieces go up in the black the backdrop goes up in: the first
    frame with light after it is the whole screen, and the black is short."""
    sess = playing(core, "pieces-over-a-picture")
    frames = []
    for _ in range(LIMIT):
        sess.console.run(1)
        frames.append(pixels(sess.image()))
        if up(sess) and max(map(max, frames[-1])) > 24:
            break
    assert up(sess), "the satchel never opened"
    for _ in range(SETTLE):
        sess.advance()
    assert frames[-1] == pixels(sess.image()), (
        "the first frame with the satchel up is not the whole of it")
    black = 0
    for frame in reversed(frames[:-1]):
        if max(map(max, frame)) > 24:
            break
        black += 1
    assert black <= BLACK_MAX, "the screen is black for %d frames" % black
