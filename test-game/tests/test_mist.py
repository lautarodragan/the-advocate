"""A veil enlarged past what BG3's tilemap holds, over a panorama of the
map's own: The Way's intro (its map 29), which slides its mist,
`cloudsky`, at 250 % from (500, 141) to (0, 120) in sixteen seconds,
45 % transparent, and shows it again at the start, over and over.

At 250 % the mist is 1280x565 on the console, and the screen shows 656x243
of it in the slide; BG3's tilemap, the only layer a veil has over a
panorama that is seen —see `test_veil_in_bg3.py`—, holds 512x256 and is
no ring. So until 2026-12-11 it was left out, and The Way's intro showed
its sky without its mist: taro saw it, in
`tasks/the-way-the-mist-pictures-are-not-drawn.md` in the tasks
repository.

The mist, map 84, is the haze's slab and sky —map 68— with The Way's
page: `Haze`, two copies of a mist side by side as `cloudsky` is, in its
place. The converter draws in BG3 only the part of it the screen shows,
and, since that part is wider than the tilemap and the picture repeats
across, at the zoom whose repeat is the tilemap's 512 —200 %—, where the
layer's own wrap carries the slide on: see `veil_window` in the
converter's `pictures.rs`.

Seen red with the tools before the change: the picture left out, no
`VEIL_UP`, and the build listing the mist's `veil-left-out`.
"""

import json
import os

from rm2k_snes_harness import cartridge, core_name, golden

from arrival import at, guided

MIST = 84
# The parallel page shows the mist on its first frame; later, slid a good
# way; and after the sixteen seconds, shown at the start again.
SETTLED = 30
LATER = 600
AGAIN = 990


def test_the_mist_slides_in_bg3_over_its_sky(core):
    sess = guided(core, "Mist", MIST)
    at(sess, SETTLED)
    assert not sess.byte("BIG_FLAGS") & sess.symbol("BIG_ON"), (
        "the mist is up as a big picture, over the sky")
    assert sess.byte("VEIL_UP"), "the mist is not up as the map's veil"
    assert sess.byte("VEIL_BG3"), "the mist is not BG3's"
    assert sess.byte("PANO_ON") == 3, "the sky is not BG2's"
    first = veil_x(sess)
    # Each core its own golden, as the haze's: see `test_veil_in_bg3.py`.
    suffix = "" if core_name(core) == "snes9x" else "-" + core_name(core)
    golden("mist" + suffix, sess.image(), core)
    at(sess, LATER)
    later = veil_x(sess)
    # RM2k slides the picture left, so the screen goes right over it.
    assert later > first, "the mist did not slide"
    golden("mist-later" + suffix, sess.image(), core)
    at(sess, AGAIN)
    assert veil_x(sess) < later, "the mist was not shown at the start again"


def veil_x(sess):
    """Where the veil is across, in pixels: the high word of `VEIL_X`, 16.16."""
    low, high = sess.console.ram((sess.symbol("VEIL_X") & 0x1FFFF) + 2, 2)
    return low | (high << 8)


def losses(kind, map_):
    with open(os.path.join(cartridge().directory, "degradations.json")) as file:
        degradations = json.load(file)
    return [loss for loss in degradations["losses"]
            if loss["kind"] == kind and loss.get("map") == map_]


def test_the_build_lists_the_mist_in_bg3():
    assert not losses("veil-left-out", MIST)
    veil = losses("picture-as-veil", MIST)
    assert len(veil) == 1, veil
    assert '"Haze"' in veil[0]["text"] and "in BG3" in veil[0]["text"], veil
