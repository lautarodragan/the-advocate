"""Small pictures over a big one: the case `small-over-big`, on the meadow.

A big picture is drawn on BG1 in mode 1 with the map hidden —see
`big_picture.s` in the runtime—, and its tiles go where the sprites' are
unless they leave room for them. Since 2026-12-14 **every big picture that
leaves the sprite bank alone keeps the small pictures over it**: one of up
to 512 tiles goes from VRAM word $2000, past the 512 object tiles. Until
then only one drawn over its map's still panorama kept them —Zounds' skill
screen—: see `tasks/desert-nightmare-the-town-map-has-no-cursor.md` in the
tasks repository.

`small-over-big` shows `Digit1` as picture 1, `Curtain` —RM2k's whole
screen of one colour, one tile— as picture 2 and `Digit3` as picture 3:
RM2k draws the higher number over the lower, so the 3 is seen over the
curtain and the 1 is not. The digits are where the case `pictures` shows
them: the meadow's sprite palettes have no room for the same ones
anywhere else.

Seen red with the tools before the change: no digit over the curtain.
"""

from rm2k_snes_harness import golden

from play import playing

# The ticks the screen is given to come back on after the load.
SETTLE = 4
# The digits' centres, RM2k's (x, y) on its 320x240, and where they land
# on the console's 256x224; a square around each is looked at.
DIGIT1 = (40 * 256 // 320, 40 * 224 // 240)
DIGIT3 = (64 * 256 // 320, 40 * 224 // 240)
AROUND = 8
# How long a step of the case is looked for: it waits two seconds.
STEP = 240


def colours(sess, centre):
    """The colours of the screen in a square around `centre`."""
    image = sess.image().convert("RGB")
    pixels = image.load()
    cx, cy = centre
    return {pixels[x, y]
            for x in range(cx - AROUND, cx + AROUND)
            for y in range(cy - AROUND, cy + AROUND)}


def big_up(sess):
    sess.until("the big picture up",
               lambda: sess.byte("BIG_FLAGS") & sess.symbol("BIG_ON"), STEP)
    for _ in range(SETTLE):
        sess.advance()


def test_a_small_picture_of_a_higher_number_is_seen_over_a_big_one(core):
    sess = playing(core, "small-over-big")
    big_up(sess)
    assert len(colours(sess, DIGIT3)) > 1, (
        "picture 3, a digit, is not seen over picture 2, the curtain")
    assert len(colours(sess, DIGIT1)) == 1, (
        "picture 1, a digit, is seen over picture 2, the curtain, which "
        "RM2k draws over it")
    golden("small-over-big", sess.image(), core)
    sess.until("the case over", sess.has_control, 600)

