"""A veil on a map with a panorama of its own is left out: the map and its
panorama are seen, without the picture.

A picture shown over the whole screen half see-through is a map's veil,
blended over the map in BG2 —`veil_for_map` in the converter's
`pictures.rs`—; but a map with a panorama of its own has the panorama in
that layer. Until 2026-12-01 such a picture stayed the big picture it
always was, which takes the map off the screen: Vampires Dawn's mountains
showed nothing but their clouds. Since then it is left out, taro's choice,
and the build says so for each map in `degradations.json`, as
`veil-left-out`: see
`tasks/vampires-dawn-clouds-over-a-panorama-still-hide-the-map.md` in the
tasks repository.

The ridge, map 66, is the lookout's slab of grass in the night sky,
`Stars`, with a parallel page that slides `Scroll` —bars like lines of
text, taller than the screen— up over it at transparency 40, again and
again, as Vampires Dawn's clouds slide sideways. It slides so that it is
not a picture that stays put, which the test game's `map_pictures` would
draw into the map. Seen red with the tools before the change: the page
came up as a big picture, `BIG_ON`, and hid the slab and the sky, and the
build listed no `veil-left-out`.
"""

import json
import os

from rm2k_snes_harness import cartridge, golden

from arrival import at, guided

RIDGE = 66
# Long enough for the parallel page to have shown the picture, which it does
# on the first frame it runs.
SETTLED = 30


def test_the_ridge_shows_its_map_and_panorama_without_the_picture(core):
    sess = guided(core, "Ridge", RIDGE)
    at(sess, SETTLED)
    assert not sess.byte("BIG_FLAGS") & sess.symbol("BIG_ON"), (
        "the scroll is up as a big picture, over the ridge")
    golden("veil-left-out-ridge", sess.image(), core)


def test_the_build_lists_the_veil_left_out():
    with open(os.path.join(cartridge().directory, "degradations.json")) as file:
        degradations = json.load(file)
    lost = [loss for loss in degradations["losses"]
            if loss["kind"] == "veil-left-out" and loss.get("map") == RIDGE]
    assert len(lost) == 1, lost
    assert '"Scroll"' in lost[0]["text"] and "left out" in lost[0]["text"], lost
