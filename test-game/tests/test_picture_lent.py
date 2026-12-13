"""A picture in the free entries of a character's palette, on the monitor
(map 86): the clearing's field with six characters whose palettes, the
hero's and the battle animation's box take the eight sprite palettes.

Its director shows a camera's red tally light, one colour and the blends
its scaling to the screen leaves, as A Blurred Line's "REC" on map 45 does,
and tints the screen dark. With no
palette left for it the picture was not drawn until 2026-12-13; now its
colours go in the entries the pinwheel's palette leaves free —`lend_pictures`
in Wally—, and the console writes them untinted over the screen's tint,
since RM2k 2000 does not tone a picture with the screen. The characters
around it take the tint.
"""

from rm2k_snes_harness import golden, retro

from arrival import arrived, at

MONITOR = 86

# The light's red, (200, 0, 0) in the file, at the console's 15 bits: the
# tint would darken it.
RED = (25, 0, 0)


def test_the_light_is_drawn_untinted_in_a_characters_palette(core):
    sess = arrived(core, "picture-lent", MONITOR)
    # The director shows it, waits half a second —a `Wait` counts tenths—
    # and tints the screen at once.
    at(sess, 60)
    image = sess.image()
    pixels = retro.fifteen_bits(image)
    reds = sum(1 for p in pixels if tuple(p) == RED)
    assert reds > 20, (
        "the light's red is drawn on %d pixels: the picture is not seen, or "
        "it took the screen's tint" % reds)
    golden("picture-lent-60", image, core)
