"""A map with more tiles than VRAM holds at 8 bits, its ground at 4, in mode 1.

The emporium, map 780, draws every lower tile of its ChipSet once, the upper
ones nobody walks behind over three floors, a pond that moves and three
crowns the hero walks behind: at 8 bits its ground has to be fused to fit, a
tile drawn for another like it. `[graphics] four_bit_ground` puts it at 4,
where a tile takes half: BG1 at 4 bits in palettes of its own, BG2 the layer
above and the window as in mode 3, and nothing in BG3 —`background::mode1::ground`
in Wally, `ground4_find` in `runtime/pano.s`—. The arcade, map 781, is the
same on a map that loops both ways, whose cells `wrap.s` builds.

What is looked at is what shares the ground's palettes, its tiles or the mode:
the hero behind a crown and in front of the ground, an event above him over
it, the pond's drawings, a box with its window and one without it over the
layer above, a tint, a `TileSubstitution`, a flash that leaves no trace, a big
picture and a small one that give the map back, the rain, the pause menu, and
a battle and the map after it.
"""

import json
import os

from rm2k_snes_harness import cartridge, core_name, golden

from arrival import at, guided
from play import open_the_pause_menu, step, tap
from test_dressed_through_a_battle import win
from test_promenade import animation_ticks

EMPORIUM, ARCADE = 780, 781
STEP = 3320
SETTLED = 10
LIMIT = 900
# The ticks the pond's water and the animated tiles beside it take to come
# round together.
POND = 96
MENU_SETTLED = 40


def bought(sess, number):
    """The Merchant talked to once more: his page's commands run up to the one
    that says which it was."""
    sess.press("a")
    sess.until("step %d" % number, lambda: sess.variable(STEP) == number, LIMIT, seen=True)


def looks(sess, name, core, pond=False):
    """Against the golden, each core its own: the Ghost is mixed at half, and
    snes9x keeps a bit bsnes drops —see `test_shades.py`—. The pond is
    blanked unless asked: which of its drawings is up depends on how long the
    way there through the guide's menus is."""
    suffix = "" if core_name(core) == "snes9x" else "-" + core_name(core)
    image = sess.image().convert("RGB")
    if not pond:
        left, top = -sess.word("camera_x"), -sess.word("camera_y")
        image.paste((0, 0, 0), tuple(
            max(0, v) for v in (left + 2 * 16, top + 4 * 16, left + 6 * 16, top + 9 * 16)))
    golden(name + suffix, image, core)


def test_the_emporium_is_drawn_whole(core):
    sess = guided(core, "Emporium", EMPORIUM)
    at(sess, SETTLED)
    assert sess.byte("GROUND4_ON"), "the emporium's ground is not at 4 bits"
    assert not sess.byte("PANO_ON"), "the emporium shows a panorama"
    sess.until("the pond's first drawing",
               lambda: animation_ticks(sess) % POND == 0, POND + 1, seen=True)
    looks(sess, "emporium", core, pond=True)
    open_the_pause_menu(sess)
    tap(sess, "b")
    sess.console.run(MENU_SETTLED)
    assert not sess.byte("menu_open"), "the pause menu did not close"


def test_the_hero_walks_behind_a_crown_and_over_every_tile(core):
    sess = guided(core, "Emporium", EMPORIUM)
    step(sess, "right", 2)
    sess.run(SETTLED)
    looks(sess, "emporium-behind-a-crown", core)
    # Down between the stall's tiles, whose columns and rows come in.
    step(sess, "right", 4)
    step(sess, "down", 14)
    sess.run(SETTLED)
    looks(sess, "emporium-far", core)


def still(sess):
    """The screen past the pond's last column, which its water does not move."""
    image = sess.image().convert("RGB")
    left = 7 * 16 - sess.word("camera_x")
    return image.crop((left, 0, image.width, image.height))


def crown(sess):
    """The middle of the crown beside the Merchant, which nothing else is
    over."""
    left = 12 * 16 - sess.word("camera_x")
    top = 7 * 16 - sess.word("camera_y")
    return sess.image().convert("RGB").crop((left + 8, top + 8, left + 24, top + 24))


def test_what_shares_the_ground_s_palettes_and_its_mode(core):
    sess = guided(core, "Emporium", EMPORIUM)
    at(sess, SETTLED)
    sess.press("a")
    sess.until("the box with its window", sess.box_up, LIMIT, seen=True)
    looks(sess, "emporium-box", core)
    bought(sess, 1)
    sess.until_control()
    sess.press("a")
    sess.until("the box without it", sess.box_up, LIMIT, seen=True)
    looks(sess, "emporium-bare-box", core)
    bought(sess, 2)
    sess.until_control()
    bought(sess, 3)
    sess.until_control()
    sess.run(SETTLED)
    looks(sess, "emporium-tinted", core)
    bought(sess, 4)
    sess.until_control()
    sess.run(SETTLED)
    looks(sess, "emporium-paved", core)
    before = still(sess)
    # A flash, a big picture that hides the map and a small one over it: each
    # gives it back as it was.
    bought(sess, 5)
    sess.until_control()
    sess.run(SETTLED)
    assert still(sess) == before, "the flash left something of itself"
    bought(sess, 6)
    sess.until_control()
    sess.run(SETTLED)
    assert still(sess) != before, "the curtain is not up"
    bought(sess, 7)
    sess.until_control()
    sess.run(SETTLED)
    assert still(sess) == before, "the map did not come back from the curtain"
    assert sess.byte("GROUND4_ON")
    bought(sess, 8)
    sess.until_control()
    sess.run(SETTLED)
    looks(sess, "emporium-digit", core)
    bought(sess, 9)
    sess.until_control()
    sess.run(SETTLED)
    assert still(sess) == before, "the digit left something of itself"
    bought(sess, 10)
    # In front of the crown, which is the layer above: drawn where mode 3 has
    # them, the drops would be behind it.
    dry = crown(sess)
    sess.until("a drop over the crown", lambda: crown(sess) != dry, LIMIT, seen=True)


def test_a_battle_gives_the_emporium_back(core):
    sess = guided(core, "Emporium", EMPORIUM)
    at(sess, SETTLED)
    before = still(sess)
    # The Pest stands beside the Merchant.
    step(sess, "right", 1)
    sess.run(4, holding=("down",))
    sess.console.hold("a")
    sess.console.run(4)
    sess.console.hold()
    win(sess)
    sess.until_control()
    step(sess, "left", 1)
    sess.run(SETTLED)
    sess.run(4, holding=("down",))
    sess.run(SETTLED)
    assert sess.byte("GROUND4_ON")
    assert still(sess) == before, "the battle did not give the map back"


def test_the_arcade_loops_with_its_ground_at_4_bits(core):
    sess = guided(core, "Arcade", ARCADE)
    assert sess.byte("GROUND4_ON"), "the arcade's ground is not at 4 bits"
    # Up across row 0 to the far side, whose cells are the floors' tiles.
    step(sess, "up", 14)
    assert sess.cell()[1] > 20, "the hero did not go across the edge"
    sess.run(SETTLED)
    golden("arcade-across", sess.image(), core)


def test_the_build_says_why_and_fuses_nothing():
    with open(os.path.join(cartridge().directory, "converter.log")) as file:
        log = file.read()
    for number in (EMPORIUM, ARCADE):
        assert ("map %d: its ground goes at 4 bits, in mode 1, as the project "
                "asks" % number) in log
    with open(os.path.join(cartridge().directory, "degradations.json")) as file:
        degradations = json.load(file)
    fused = [loss for loss in degradations["losses"]
             if loss["kind"] == "background-tiles-fused"
             and loss.get("map") in (EMPORIUM, ARCADE)]
    assert not fused, fused
