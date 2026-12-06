"""A veil's map the project lists in `[graphics] veil_over_mode1` goes in
mode 1: the ground at 4 bits in BG1, the layer above at 4 bits in BG2, in
front of the hero to the pixel, and the veil a 2-bit panorama in BG3,
blended at half over both.

A picture shown over the whole screen half see-through is a map's veil
—`veil_for_map` in the converter's `pictures.rs`—. On a map with no
panorama of its own it goes in BG2, so the layer above has no layer and is
flattened into BG1 with the ground, each 8x8 cell wholly in front of the
hero or behind him: the canopy's, `test_veil_left_out.py`, and Vampires
Dawn's Schauerwald. taro chose on 2026-12-05 to have the other way too,
map by map —`UnderTheVeil` in Wally's `request.rs`, and
`tasks/a-veil-over-mode-1-the-layer-above-in-bg2.md` in the tasks
repository—. The veil there is a mode-1 panorama, whose most drawn colour
goes to the screen's backdrop: the math on the backdrop blends it with the
rest, which without it showed as an opaque grey along the mist's bands
(`BG3_MATH` in `veil.s`).

The fogwood, map 70, is grass with six of the Exterior's trees, all four
tiles of each above the hero, under the canopy's page sliding `Scroll` up
at transparency 40; the guide leaves the hero right below the middle tree,
whose trunk is drawn over his head and not over the rest of him: the cells
flattened would put him wholly in front of it or wholly behind.
"""

import json
import os

from rm2k_snes_harness import cartridge, core_name, golden

from arrival import at, guided

FOGWOOD = 70
# The parallel page shows the mist on its first frame; and later, slid up.
SETTLED = 30
LATER = 200


def test_the_fogwood_goes_over_mode1_with_its_trees_over_the_hero(core):
    sess = guided(core, "Fogwood", FOGWOOD)
    at(sess, SETTLED)
    assert not sess.byte("BIG_FLAGS") & sess.symbol("BIG_ON"), (
        "the scroll is up as a big picture, over the fogwood")
    assert sess.byte("VEIL_UP"), "the scroll is not up as the fogwood's veil"
    assert sess.byte("VEIL_BG3") == sess.symbol("VEIL_SELF_FLAG"), (
        "the fogwood's veil is not the panorama in BG3")
    assert sess.byte("PANO_ON") == 1, "the fogwood is not in mode 1"
    # Each core its own golden: the veil is blended at half, and snes9x
    # hands out its frames in RGB565, whose sixth bit of green keeps the
    # half that bsnes's 15 bits drop —see the haze's in
    # `test_veil_in_bg3.py`—.
    suffix = "" if core_name(core) == "snes9x" else "-" + core_name(core)
    golden("veil-over-mode1-fogwood" + suffix, sess.image(), core)
    at(sess, LATER)
    golden("veil-over-mode1-fogwood-later" + suffix, sess.image(), core)


def test_the_build_lists_the_fogwood_s_veil_over_mode1():
    with open(os.path.join(cartridge().directory, "degradations.json")) as file:
        degradations = json.load(file)
    veil = [loss for loss in degradations["losses"]
            if loss["kind"] == "picture-as-veil" and loss.get("map") == FOGWOOD]
    assert len(veil) == 1, veil
    assert '"Scroll"' in veil[0]["text"], veil
    assert "in BG3, over mode 1" in veil[0]["text"], veil
    assert "flattened" not in veil[0]["text"], veil
