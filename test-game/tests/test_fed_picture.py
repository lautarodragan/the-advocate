"""A big picture taller than the layer, scrolled: the reel, the gallery's
page for `big-picture-reel`. `Reel` is 320x1000, five pages with a gap
between them, shown just below the screen and taken up 1120 lines in ten
seconds, until its last page is in the middle of the screen; then back down
500 in one second, up again in two tenths, and to another place at once.

Its canvas, the screen and the picture under it, is 145 rows of cells, and
the layer holds 64: the cartridge carries it row by row and the console
keeps in VRAM the 32 rows around the screen —"The layer fed row by row" in
the runtime's `big_picture_rows.s`—. And the move is 1045 lines of the console's
in 600 frames, past the byte the other channels' ramp has for each: the
scroll has a ramp of its own, a step every frame —`big_y_step`—, while the
tone, which the same move takes to red, steps every third.

In snes9x and in bsnes. Seen red on 2026-12-23 with the tools of the commit
before: the picture was cut to the screen where it is shown, which is
nothing of it, so the screen stayed black all along, and the scroll went 255
lines in 510 frames and stopped. The Longing Ribbon's credits are a picture
of 939 lines that goes up for 56 seconds.
"""

from rm2k_snes_harness import golden

from arrival import arrived, at

GALLERY = 30
# Where the first move takes the layer, and in how many frames: the corner
# from 224 of the console's lines to `(-380 - 500) * 14 / 15`, rounded down.
LINES, FRAMES = 224 + 822, 600
# The tone's ramp: a step every third frame, the frames' high byte plus one.
PACE = 3


def word(sess, name):
    return int.from_bytes(sess.console.ram(sess._ram(name), 2), "little")


def up(sess):
    return bool(sess.byte("BIG_FLAGS") & sess.symbol("BIG_ON"))


def test_the_reel_goes_up_a_line_at_a_time(core):
    """The scroll on every frame of the first move is `lines × n / frames`,
    rounded down, and the red of the tone `100 × step / steps` over 100,
    with a step every third frame."""
    sess = arrived(core, "big-picture-reel", GALLERY)
    sess.until("the reel up", lambda: up(sess), 120)
    sess.until("the move started", lambda: word(sess, "BIG_Y") != 0, 30)
    seen = []
    for _ in range(FRAMES + 20):
        seen.append((word(sess, "BIG_Y"), sess.byte("BIG_TONE")))
        sess.advance()
    assert seen[-1] == (LINES, 200), "where the move leaves it"
    # The first frame read is some frames into the ramp: which one.
    first = next(n for n in range(1, 9)
                 if all(seen[k][0] == LINES * (n + k) // FRAMES
                        for k in range(8)))
    steps = FRAMES // PACE
    for k, (y, red) in enumerate(seen):
        n = min(first + k, FRAMES)
        assert y == LINES * n // FRAMES, "the scroll, %d frames in" % n
        step = min(n // PACE, steps)
        assert red == 100 + 100 * step // steps, "the red, %d frames in" % n


# The ticks, from the arrival: a page and a half up, three pages up, the
# top; halfway back down, and down; after the move too fast for the rows to
# be fed one by one; and after the jump.
TICKS = (2, 150, 400, 615, 662, 705, 760, 790)


def test_the_reel(core):
    sess = arrived(core, "big-picture-reel", GALLERY)
    for tick in TICKS:
        at(sess, tick)
        assert up(sess), "the reel is not up at tick %d" % tick
        golden("big-picture-reel-%d" % tick, sess.image(), core)
    sess.until("the reel over", lambda: not up(sess), 200)
