"""A translucent event that walks, mixed by the colour math, on the ghost
walk (map 89): the monitor's field with six opaque characters and a ghost
—the pinwheel's red stripes, translucent— whose route walks it from the
grass up onto a strip of another floor, 5072, and back.

Baked against the floor where it starts, as every translucent event was
until 2026-12-13, it carried that grass onto the strip. Now the converter
leaves a translucent event that moves unbaked, in a sprite palette of 4 to
7, and the map turns on the console's colour math, which mixes it at half
with the map's layers wherever it walks —`colour_math` in the converter,
`fit_mixed` in Wally, `mixed_blend` in the runtime—. The six characters
and the hero take more than the four palettes the opaque side is left:
three pairs of theirs are joined, which the build's log says.

What it does not do, against RM2k, is in the book's "Translucent events end
up opaque": half and not 160 of 255, and only the map's layers through it.
"""

from rm2k_snes_harness import golden, retro

from arrival import at, guided

GHOST_WALK = 89

# The ghost's three reds, the pinwheel's stripes, at the console's 15 bits:
# no opaque character draws them, so one is seen only where the ghost is
# drawn without the math.
REDS = {(22, 4, 4), (30, 6, 6), (14, 2, 2)}

# On the grass of its first cell, and three steps up on the strip.
ON_THE_GRASS, ON_THE_STRIP = 200, 240


def reddish(image):
    """The pixels of the frame, and the colours in it that are red ahead of
    green and blue —the ghost's stripes mixed, the strip, a sitter's
    coat—."""
    pixels = [tuple(p) for p in retro.fifteen_bits(image)]
    colours = {(r, g, b) for (r, g, b) in pixels if r > g + 3 and r > b + 3}
    return pixels, colours


def test_the_ghost_is_mixed_with_the_floor_wherever_it_walks(core):
    sess = guided(core, "Ghost walk", GHOST_WALK)
    images, seen = {}, {}
    for tick in (ON_THE_GRASS, ON_THE_STRIP):
        at(sess, tick)
        images[tick] = sess.image()
        pixels, seen[tick] = reddish(images[tick])
        raw = sum(1 for p in pixels if p in REDS)
        assert raw == 0, (
            "tick %d: %d pixels in the ghost's own reds: it is drawn "
            "opaque" % (tick, raw))
    # Baked, the ghost is the same colours wherever it stands; mixed, the
    # strip under it gives colours the grass did not.
    new = seen[ON_THE_STRIP] - seen[ON_THE_GRASS]
    assert len(new) >= 3, (
        "on the strip the ghost shows %d colours it did not show on the "
        "grass: it carries the grass with it" % len(new))
    for tick, image in images.items():
        golden("ghost-walk-%d" % tick, image, core)
