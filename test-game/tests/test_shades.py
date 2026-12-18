"""A map's shades —its translucent events above the hero that are only a
drawing— go in BG3, at 2 bits, and the colour math blends them at half over
the ground, the layer above and the backdrop, and not over the characters.

RM2k draws them at 62 % over everything under them, the hero included.
Painted into the map's own colours they came out in one or two colours or
as black bars, and taro chose the console's colour math instead, without
darkening the hero (2026-12-04 and 2026-12-07,
`tasks/vampires-dawn-lights-and-shadows-over-the-hero.md` in the tasks
repository). So the map goes in mode 1 —the ground at 4 bits in BG1, the
layer above in BG2—, BG3 streams with the ground from each block's cells
in WRAM, and the shades are a veil with holes always up: see
`runtime/shade.s`.

The shadows, map 71, is 40x30 of grass with four of the Exterior's trees
above the hero, dark blots and beams of light from `CharSet/Shade.png`,
translucent above the hero. The guide leaves the hero under a blot,
facing the watcher under another; the pause menu, opened and closed, gives
back the same screen; the watcher's box goes over them whole,
BG3 off the subscreen on its lines; then he tints the screen night blue,
and walking to the far corner the shades there came in with the ground's
columns and rows, and the tree there, the layer above, is tinted with the
ground —the tint had once taken the shades for a veil, whose layer above
it leaves alone—.
"""

import json
import os

from rm2k_snes_harness import cartridge, core_name, golden

from arrival import at, guided
from play import open_the_pause_menu, step, tap

SHADOWS = 71
SETTLED = 10
# The box typed whole, waiting for A.
BOX_LIMIT = 300
# Frames from the B that closes the pause menu to the map drawn again.
MENU_SETTLED = 40


def test_the_shadows_shades_are_blended_over_the_map_and_not_the_characters(core):
    sess = guided(core, "Shadows", SHADOWS)
    at(sess, SETTLED)
    assert sess.byte("VEIL_SHADE"), "the shadows' shades are not up"
    assert sess.byte("VEIL_UP") and sess.byte("VEIL_SEEN"), (
        "the shadows' shades are not blended")
    assert not sess.byte("PANO_ON"), "the shadows show a panorama"
    # Each core its own golden: the blend is at half, and snes9x hands out
    # its frames in RGB565, whose sixth bit of green keeps the half that
    # bsnes's 15 bits drop —see the haze's in `test_veil_in_bg3.py`—.
    suffix = "" if core_name(core) == "snes9x" else "-" + core_name(core)
    golden("shades-shadows" + suffix, sess.image(), core)
    # The pause menu covers the map and gives it back: the shades with it,
    # the same screen as before it.
    open_the_pause_menu(sess)
    tap(sess, "b")
    sess.console.run(MENU_SETTLED)
    assert not sess.byte("menu_open"), "the pause menu did not close"
    golden("shades-shadows" + suffix, sess.image(), core)
    sess.press("a")
    sess.until("the watcher's box", sess.box_up, BOX_LIMIT, seen=True)
    golden("shades-shadows-box" + suffix, sess.image(), core)
    sess.press("a")
    sess.until_control()
    # To the far corner: right and down, along cells no shade blocks.
    step(sess, "right", 22)
    step(sess, "down", 12)
    golden("shades-shadows-far" + suffix, sess.image(), core)


def test_the_build_puts_the_shadows_shades_in_bg3():
    with open(os.path.join(cartridge().directory, "converter.log")) as file:
        log = file.read()
    assert ("map %d: 12 translucent decorative event(s) above the hero go in BG3"
            % SHADOWS) in log, "the converter does not say the shades went in BG3"
    with open(os.path.join(cartridge().directory, "degradations.json")) as file:
        degradations = json.load(file)
    left_out = [loss for loss in degradations["losses"]
                if loss["kind"] == "shades-left-out"]
    assert not left_out, left_out
