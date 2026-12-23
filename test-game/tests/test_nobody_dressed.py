"""A hero with no graphic who is given one on a map with walkers.

The console draws the hero from block 0 of the map's sprite bank, always:
`place_hero` uploads his pose there. The converter kept that block for him
only when some leader had a graphic, so a party led by someone with no
picture —Nobody, actor 14— left block 0 to the map's first slot, and when
the hero was given a graphic on that map the two shared it: each was drawn
with whichever pose went up last. The Way starts that way —Rhue is an empty
cell of `WayAnimals2`, and E1Map1 gives him his own CharSet with
`ChangeSpriteAssociation`—, and on E1Map1 he was dark dots, the river's
ripples, while a ripple showed him in light blue. The task is
`the-way-the-hero-is-not-drawn-on-e1map1`, in the-advocate-work.

In `release` it cannot happen: who can lead is the whole cartridge's, and
the Hero, actor 1, has a picture. So the `nobody-dressed` cartridge is that
game: led by Nobody, its one case sends the hero to the workshop, map 29,
where the Mover walks, and the director's page gives the hero `People3` 0
with a route's command 34 —the tester's `graphic-hero-own`—. A
`ChangeSpriteAssociation` on the leader takes the same graphic table and
the same block.

What is compared is the silhouette, against the CharSet's cell —see
`sheet.py`—, and the colours in the golden. With no leader drawn there is no
leaders' slot for `People3` to go in with its own colours, as it does in
`release`: until 2026-12-23 it was lent one of the map's palettes, and now
the graphics only the hero shows get a slot of theirs. See `Looks` in Wally's
split.
"""

import pytest

from rm2k_snes_harness import Session, core_name, golden

import sheet

CARTRIDGE = "nobody-dressed"
WORKSHOP = 29
GRAPHIC = ("People3", 0)
# Long enough for the Mover to take a few steps: before the fix it drew
# the hero's pose from the first of them, a second hero above him.
TICKS = 60
UP = 20


def showing_the_hero(sess):
    """Where on screen an object shows one of `People3` 0's three cells for
    where the hero faces."""
    direction = sess.byte("hero_dir")
    return {place for column in range(3)
            for place in sheet.shows(sess, GRAPHIC, direction, column)}


def dressed(core):
    sess = Session(core, on=CARTRIDGE)
    sess.until("control on the workshop",
               lambda: sess.map_() == WORKSHOP and sess.has_control(), 900)
    return sess


def test_a_hero_given_a_graphic_keeps_his_block(core):
    """Standing under the Mover, and then walking each way: exactly
    one object on screen shows a cell of `People3` 0 for where the hero
    faces, his. Two, and someone else draws from his block; none, and he
    is drawn with someone else's pose."""
    if core_name(core) == "bsnes":
        # Its libretro core exposes no VRAM, which `sheet` reads: see
        # `test_marchers.py`.
        pytest.skip("bsnes's core does not expose the VRAM")
    sess = dressed(core)
    # Up, toward the Mover, who walks above where the hero lands: in view,
    # its steps go up into its slot.
    sess.run(UP, holding=("up",))
    for tick in range(TICKS):
        sess.run(1)
        shown = showing_the_hero(sess)
        assert len(shown) == 1, (
            "standing, tick %d: %d objects show the hero's cell: block 0 is "
            "not his alone" % (tick, len(shown)))
    for direction in ("right", "down", "left", "up"):
        sess.run(12, holding=(direction,))
        sess.run(4)
        shown = showing_the_hero(sess)
        assert len(shown) == 1, (
            "after walking %s, %d objects show the hero's cell"
            % (direction, len(shown)))


def test_a_hero_given_a_graphic_is_drawn(core):
    """The workshop under the Mover, on both cores."""
    sess = dressed(core)
    sess.run(UP, holding=("up",))
    sess.run(TICKS)
    golden("nobody-dressed", sess.image(), core)
