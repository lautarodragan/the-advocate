"""A veil over a panorama of the map's own that is seen goes in BG3, in mode
1: the map at 4 bits in BG1, the panorama in BG2, and the veil at 2 bits
in BG3, blended at half over both.

A picture shown over the whole screen half see-through is a map's veil
—`veil_for_map` in the converter's `pictures.rs`—, which goes in BG2 as a
panorama in mode 3. A map whose own panorama is seen has it in BG2, so
from 2026-12-01 such a picture was left out (`test_veil_left_out.py`);
the same day taro chose to build a way for it, and since then, when it
fits, the map goes `veiled`: see `Way::Veiled` in Wally and
`tasks/a-veil-over-a-scrolling-panorama-in-mode-1.md` in the tasks
repository. It is what Vampires Dawn's mountains needed: clouds drifting
over a panorama that scrolls on its own on both axes.

The haze, map 68, is the ridge's slab of grass in the night sky, `Stars`,
which here loops and scrolls on its own across and down, under a parallel
page that slides `Haze` —two copies of a mist side by side— one copy's
width every ten seconds at transparency 40, as Vampires Dawn's clouds.
The two scroll apart: the sky by its own speed in BG2, the mist where its
`MovePicture` takes it, in BG3.

Seen red with the tools before the change: the picture left out, no
`VEIL_UP`, and the build listing the haze's `veil-left-out`.
"""

import json
import os

from rm2k_snes_harness import cartridge, core_name, golden

from arrival import at, guided
from play import talk

HAZE = 68
# The parallel page shows the mist on its first frame; and later, the mist
# slid a good way and the sky scrolled on both axes.
SETTLED = 30
LATER = 300
# The watcher's box typed out.
TYPED = 120


def test_the_haze_shows_its_veil_in_bg3_over_its_sky(core):
    sess = guided(core, "Haze", HAZE)
    at(sess, SETTLED)
    assert not sess.byte("BIG_FLAGS") & sess.symbol("BIG_ON"), (
        "the mist is up as a big picture, over the haze")
    assert sess.byte("VEIL_UP"), "the mist is not up as the haze's veil"
    assert sess.byte("VEIL_BG3"), "the haze's veil is not BG3's"
    assert sess.byte("PANO_ON") == 3, "the haze's sky is not BG2's"
    first = veil_x(sess)
    # Each core its own golden: the veil is blended at half, and snes9x
    # hands out its frames in RGB565, whose sixth bit of green keeps the
    # half that bsnes's 15 bits drop —see the canopy's in
    # `test_veil_left_out.py`—. The goldens' 15-bit comparison sees it.
    suffix = "" if core_name(core) == "snes9x" else "-" + core_name(core)
    golden("veil-in-bg3-haze" + suffix, sess.image(), core)
    at(sess, LATER)
    assert veil_x(sess) > first, "the mist did not slide"
    golden("veil-in-bg3-haze-later" + suffix, sess.image(), core)


def test_the_message_window_goes_over_the_haze_unblended(core):
    """On the window's lines the screens go back to the map's, as under a
    veil in BG2: BG3 off the main screen there, so the window is drawn as
    it is, and the mist goes on around it."""
    sess = guided(core, "Haze", HAZE)
    at(sess, SETTLED)
    talk(sess, "down")
    sess.until("the box", sess.box_up, 300)
    sess.console.run(TYPED)
    assert sess.byte("VEIL_UP"), "the mist went down with the box"
    suffix = "" if core_name(core) == "snes9x" else "-" + core_name(core)
    golden("veil-in-bg3-haze-message" + suffix, sess.image(), core)


def veil_x(sess):
    """Where the veil is across, in pixels: the high word of `VEIL_X`, 16.16."""
    low, high = sess.console.ram((sess.symbol("VEIL_X") & 0x1FFFF) + 2, 2)
    return low | (high << 8)


def losses(kind, map_):
    with open(os.path.join(cartridge().directory, "degradations.json")) as file:
        degradations = json.load(file)
    return [loss for loss in degradations["losses"]
            if loss["kind"] == kind and loss.get("map") == map_]


def test_the_build_lists_the_haze_s_veil_in_bg3():
    assert not losses("veil-left-out", HAZE)
    veil = losses("picture-as-veil", HAZE)
    assert len(veil) == 1, veil
    assert '"Haze"' in veil[0]["text"] and "in BG3" in veil[0]["text"], veil
    assert "at 2 bits" in veil[0]["text"], veil
