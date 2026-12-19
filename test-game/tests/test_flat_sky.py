"""A panorama of one colour on a map with no room for a panorama: the scree,
map 520, a pad of grass among one cell of each of many of the ChipSet's tiles,
with `Ember`, 320x240 of one red that scrolls on its own, in between.

A sky of one colour looks the same wherever it moves, so it needs no tile and
no layer: Wally draws it into the background, as the colour behind the map's
tiles —`Panorama::flat` in `layers.rs`—. Until 2026-12-19 it asked for a layer
as a painted one does, and where the map's tiles left no room for one it went
black: LISA: The First's map 32, whose sky is red.

**It is a colour of the map and not the screen's backdrop**, which no tint
reaches in mode 3 and which is black under the message window: RM2k tones a
panorama as it tones the tiles. So the map tints itself up on arrival, where a
backdrop would stay, and then says a box, whose frame's corners would let one
through.

Seen red with the tools before the change, on both cores: the sky was black.
"""

from rm2k_snes_harness import golden

from play import boot, go_to
from test_black_under_a_tint import fifteen
from test_tint_fade_saturated import toned

SCREE, STEP = 520, 3030
# `Ember`'s red, at the console's fifteen bits; and the tint.
EMBER = 168 >> 3 | 64 >> 3 << 5 | 40 >> 3 << 10
TINT = (150, 140, 170, 100)
# The hero lands on (20, 15), in the middle of the screen: two cells where the
# chequer draws nothing, beside the pad and under its corner.
SKY = [(x, y) for cx, cy in ((-4, 0), (4, 2))
       for y in range(104 + 16 * cy + 1, 104 + 16 * cy + 15)
       for x in range(120 + 16 * cx + 1, 120 + 16 * cx + 15)]


def test_a_sky_of_one_colour_shows_and_is_tinted(core):
    sess = boot(core)
    go_to(sess, "Scree")

    def at_step(step):
        sess.until("step %d" % step,
                   lambda: sess.map_() == SCREE and sess.variable(STEP) == step,
                   900, seen=True)
        sess.run(2)
        return sess.image()

    plain = at_step(1)
    assert set(fifteen(plain, SKY)) == {EMBER}, "the sky is not its red"
    assert sess.console.ram(sess.symbol("PANO_ON") & 0xFFFF, 1)[0] == 0, (
        "it took a layer")
    golden("flat-sky", plain, core)
    assert set(fifteen(at_step(2), SKY)) == {toned(EMBER, TINT)}, (
        "the tint did not reach the sky as it reaches a tile")
    assert set(fifteen(at_step(3), SKY)) == {EMBER}
    sess.run(90)
    golden("flat-sky-box", sess.image(), core)
