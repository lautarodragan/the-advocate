"""A big picture that does not cover the screen, on a map whose panorama
has a VRAM layout of its own: the cases `big-over-a-panorama`, on the
lookout (map 10, its panorama in mode 3 in "panorama"), and
`big-over-a-veil`, on the haze (map 68, "the veil's").

`Picture/Sunrise` at 60 %, 192x144 and drawn whole, is too tall for the
objects and does not cover the screen, so the console shows it as a big
picture, on BG1 in mode 1 with the map hidden; around it
the screen is the backdrop. BG2 is still on, for the message window, and
its layer above is emptied: every entry names BG2's tile 0. In those two
layouts BG2's base is at $4000, where the big picture puts its tilemap, so
tile 0 was the first sixteen entries of that tilemap's top row, and with
the picture reaching the screen's top left —which puts its tiles there—
the screen around it was a field of short dashes. It is Vampires Dawn's Alaine on
Asgarvorstellung, map 17, over the panorama `Space`: see
`tasks/vampires-dawn-alaine-s-picture-breaks-the-screen.md` in the tasks
repository, and `big_load` in the runtime's `big_picture.s`.

Seen red with the tools before the change: with the picture up, the screen
right of it and below it was not one colour.

And a box over each of them: `box-over-a-big-picture-and-a-panorama` and
`box-over-a-big-picture-and-a-veil`. On 2026-12-22 one was open, waiting for
its key, and nothing of its window was drawn; on 2026-12-23 it was, and what
mended it was not looked for, so nobody has seen this one red: see
`tasks/a-box-over-a-big-picture-is-not-seen-on-a-map-with-a-panorama.md`.
"""

import pytest

from rm2k_snes_harness import MESSAGE_SHOWN, golden

from play import playing

CASES = (("big-over-a-panorama", 10), ("big-over-a-veil", 68))
# The sunrise's centre at (100, 72) of RM2k's 320x240, at 192x144, goes
# from x 4 and the top to x 196 and y 144, which on the console's 256x224
# are 157 and 134. Past those, a margin.
RIGHT_OF = 164
BELOW = 142
# The ticks the screen is given to come back on after the load.
SETTLE = 4


def around(sess):
    """The colours of the screen right of the picture and below it."""
    image = sess.image().convert("RGB")
    width, height = image.size
    pixels = image.load()
    return ({pixels[x, y] for x in range(RIGHT_OF, width) for y in range(height)}
            | {pixels[x, y] for x in range(width) for y in range(BELOW, height)})


@pytest.mark.parametrize("name,map_id", CASES, ids=[case[0] for case in CASES])
def test_the_screen_around_a_big_picture_is_empty(core, name, map_id):
    sess = playing(core, name)
    sess.until("the picture up, on map %d" % map_id,
               lambda: (sess.map_() == map_id
                        and sess.byte("BIG_FLAGS") & sess.symbol("BIG_ON")), 600)
    for _ in range(SETTLE):
        sess.advance()
    colours = around(sess)
    assert len(colours) == 1, (
        "around the picture the screen has %d colours, not the backdrop's "
        "alone: BG2 draws something over it" % len(colours))
    golden(name, sess.image(), core)
    sess.until("the case over", sess.has_control, 600)


BOXES = (("box-over-a-big-picture-and-a-panorama", 10),
         ("box-over-a-big-picture-and-a-veil", 68))
# The lines of the console's screen the box takes, at the top.
BOX = 72


@pytest.mark.parametrize("name,map_id", BOXES, ids=[case[0] for case in BOXES])
def test_a_box_over_a_big_picture_is_seen(core, name, map_id):
    sess = playing(core, name)
    sess.until("the box typed",
               lambda: (sess.map_() == map_id and sess.byte("msg_open")
                        and sess.byte("msg_state") == MESSAGE_SHOWN
                        and not sess.byte("msg_upload")), 900)
    assert sess.byte("BIG_FLAGS") & sess.symbol("BIG_ON")
    sess.advance()
    # The window goes across the screen, and the picture ends at x 157.
    image = sess.image().convert("RGB")
    beside = image.crop((RIGHT_OF, 0, image.size[0], BOX))
    assert len(set(beside.get_flattened_data())) > 4, (
        "nothing of the window is drawn")
    golden(name, sess.image(), core)
