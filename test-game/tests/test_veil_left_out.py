"""A veil on a map with a panorama of its own is left out: the map and its
panorama are seen, without the picture; unless the map covers its
panorama everywhere, and then the picture is its veil.

A picture shown over the whole screen half see-through is a map's veil,
blended over the map in BG2 —`veil_for_map` in the converter's
`pictures.rs`—; but a map whose own panorama is seen has the panorama
or the map in that layer, or the panorama baked under a map the veil
would flatten over black —the ridge's—. Until 2026-12-01 such a picture stayed the big picture it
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

The canopy, map 67, is the ridge with grass from edge to edge: its
panorama is never seen —Wally's way for it is hidden—, which leaves BG2
free, and the picture is its veil, as on a map with no panorama —Vampires
Dawn's Schauerwald, map 8, as taro saw—. Seen red with the tools before
that change: no veil up, and the build listing the canopy's
`veil-left-out`.
"""

import json
import os

from rm2k_snes_harness import cartridge, core_name, golden

from arrival import at, guided
from play import talk

RIDGE = 66
CANOPY = 67
# Long enough for the parallel page to have shown the picture, which it does
# on the first frame it runs.
SETTLED = 30


def test_the_ridge_shows_its_map_and_panorama_without_the_picture(core):
    sess = guided(core, "Ridge", RIDGE)
    at(sess, SETTLED)
    assert not sess.byte("BIG_FLAGS") & sess.symbol("BIG_ON"), (
        "the scroll is up as a big picture, over the ridge")
    golden("veil-left-out-ridge", sess.image(), core)


def losses(kind, map_):
    with open(os.path.join(cartridge().directory, "degradations.json")) as file:
        degradations = json.load(file)
    return [loss for loss in degradations["losses"]
            if loss["kind"] == kind and loss.get("map") == map_]


def test_the_build_lists_the_veil_left_out():
    lost = losses("veil-left-out", RIDGE)
    assert len(lost) == 1, lost
    assert '"Scroll"' in lost[0]["text"] and "left out" in lost[0]["text"], lost


def test_the_canopy_shows_the_picture_as_its_veil(core):
    sess = guided(core, "Canopy", CANOPY)
    at(sess, SETTLED)
    assert not sess.byte("BIG_FLAGS") & sess.symbol("BIG_ON"), (
        "the scroll is up as a big picture, over the canopy")
    assert sess.byte("VEIL_UP"), "the scroll is not up as the canopy's veil"
    # Only snes9x's: the veil is blended at half, and snes9x's core hands
    # out its frames in RGB565, whose sixth bit of green keeps the half
    # that the console's 15 bits drop —bsnes's capture is a step of green
    # under it on 12310 pixels, every other channel equal—.
    if core_name(core) == "snes9x":
        golden("veil-over-a-hidden-panorama-canopy", sess.image(), core)


def test_the_build_lists_the_canopy_s_veil_not_left_out():
    assert not losses("veil-left-out", CANOPY)
    veil = losses("picture-as-veil", CANOPY)
    assert len(veil) == 1 and '"Scroll"' in veil[0]["text"], veil


def test_leaving_the_canopy_s_veil_up_leaves_the_ridge_seen(core):
    """The canopy's path, below the hero, leads to the ridge with the
    canopy's veil up, and the ridge is seen as it is when the guide takes
    the hero there: the slab and the sky, its golden. The veil leaves the
    main screen to itself while it is up, and until 2026-12-01 a map in the
    same mode with no veil put nothing back: Vampires Dawn's Gebirge, after
    Schauerwald's clouds, showed only its panorama, and the ridge nothing
    but black —`tasks/vampires-dawn-gebirge-shows-only-its-panorama.md` in
    the tasks repository—."""
    sess = guided(core, "Canopy", CANOPY)
    at(sess, SETTLED)
    assert sess.byte("VEIL_UP"), "the scroll is not up as the canopy's veil"
    talk(sess, "down")
    sess.until("on the ridge", lambda: sess.map_() == RIDGE, 600)
    sess.until("the fade over", lambda: not sess.byte("fade"), 600)
    sess.run(SETTLED)
    golden("veil-left-out-ridge", sess.image(), core)
