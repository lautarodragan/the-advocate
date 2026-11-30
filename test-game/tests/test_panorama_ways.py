"""Two of the ways a map shows its panorama, on arriving and while it
scrolls on its own: in mode 3 on a map that is nothing but panorama, and
in mode 1.

Wally picks the way from what the map and its panorama say —see `Way` in
`background/panorama.rs`, in the tools—, and the cartridge's
`converter.log` says which one each map got. The ROM keeps it in
`PANO_ON`: 0, or the mode the map shows its panorama in.

* **The shaft**, map 60: every lower tile the ChipSet's transparent one
  and the layer above empty, so the screen is the panorama, `Stars`, in
  mode 3 —BG2—, falling past on its own, looped on y at speed 8, eight
  pixels a frame.
* **The depot**, map 61: a field under the night sky with a cable car and
  its cable on the layer above, over the panorama, which scrolls left on
  its own. Flattened, too much of that layer would land on the wrong side
  of the hero, so the map goes in mode 1: its two layers at four bits and
  the panorama at two, in BG3 —`ABOVE_LOST_MAX` in `layers.rs`—. The
  cable car's own test is `test_cable_car.py`.

For each: the arrival, a golden, and two captures some ticks apart, where
`PANO_AX` —what it scrolled on its own— has advanced and the screen
changed. The other ways have their maps: mode 3 under a map is the
lookout (`test_panorama_swap.py`), flattened the terrace
(`test_terrace.py`), baked the window (`test_route_transparency.py`).

They came from A Blurred Line's `tests/rpgmaker/test_panorama_golden.py`,
in the ports, on 2026-11-30: the arrivals at its maps 3, 6 and 32, in
mode 1, and 94, all panorama, and 94's scroll; a test page put the hero
on each. The arrivals at the maps its playthroughs reach stay there.
"""

import pytest

from rm2k_snes_harness import golden

from arrival import at, guided

# The map, the guide's label, the mode `PANO_ON` says, and the ticks
# between the two captures.
WAYS = (
    ("shaft", 60, "Shaft", 3, 6),
    ("depot", 61, "Depot", 1, 60),
)
# The arrival's capture, once the fade is over and the map is still.
SETTLED = 10


def position(sess):
    """How far the panorama scrolled by itself, in 1/32 of a pixel, per
    axis: `PANO_AX`."""
    raw = sess.console.ram(sess.symbol("PANO_AX") & 0xFFFF, 4)
    return raw[0] | (raw[1] << 8), raw[2] | (raw[3] << 8)


@pytest.mark.parametrize("name,map_,label,mode,between", WAYS,
                         ids=[w[0] for w in WAYS])
def test_the_arrival_and_the_scroll(core, name, map_, label, mode, between):
    sess = guided(core, label, map_)
    assert sess.console.ram(sess.symbol("PANO_ON") & 0xFFFF, 1)[0] == mode, (
        "the panorama of map %d is not in mode %d" % (map_, mode))
    at(sess, SETTLED)
    before, arrival = position(sess), sess.image()
    golden("panorama-%s-arrival" % name, arrival, core)
    at(sess, SETTLED + between)
    after = position(sess)
    assert after != before, (
        "in %d ticks the panorama of %d did not scroll: PANO_AX stayed at %s"
        % (between, map_, after))
    later = sess.image()
    assert later.tobytes() != arrival.tobytes(), (
        "PANO_AX went from %s to %s and the screen of %d is the same"
        % (before, after, map_))
    golden("panorama-%s-later" % name, later, core)
