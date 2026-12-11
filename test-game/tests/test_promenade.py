"""The hero standing on a chosen cell, and halfway along a walk with the pad.

They came from A Blurred Line's `tests/rpgmaker/test_walk_golden.py`, in
the ports, on 2026-11-30: its `standing-*` and `walking` cases, which
planted the hero on cells of its maps 1 and 261 and walked on 73, 6, 5 and
3. Here they are the promenade's, map 31, and the yard's, chosen on the
meadow's board: each case is a `Teleport` alone, and what follows is the
pad. The rest of that test —the hero on each of A Blurred Line's maps— is
its own maps, and stays there.
"""

import pytest

from rm2k_snes_harness import golden

from arrival import YARD, arrived, at

PROMENADE = 31

# Where it lands, the tick after the arrival it is looked at, and why.
STANDING = (
    # Below the crown, the layer above's 2x2 tree at (22, 14): it covers
    # the hero from the shoulders up, so the sprite is cut where the layer
    # says, and a hero not drawn at all would not give the same screen.
    ("standing-covered", (22, 16)),
    # Four walkers 8 and 9 cells below: their sprites are in the band of Y
    # 224 to 255, which the PPU reads as a little above the top of the
    # screen, so a sprite going out at the bottom came back at the top,
    # feet first. They are not drawn.
    ("standing-band", (30, 26)),
    # The same four, 6 and 7 cells below: cut by the bottom of the screen.
    # The pair goes together because the two wrong answers go opposite
    # ways.
    ("standing-peek", (30, 28)),
    # Right below the sign, an event on the layer above: it is drawn in
    # front of the hero although the hero is lower, as in RM2k, which
    # orders first by layer and then by Y.
    ("standing-behind", (35, 11)),
)


@pytest.mark.parametrize("name,cell", STANDING, ids=[case[0] for case in STANDING])
def test_standing(core, name, cell):
    sess = arrived(core, name, PROMENADE)
    at(sess, 60)
    assert sess.cell() == cell
    golden(name, sess.image(), core)


def animation_ticks(sess):
    """The ticks the ChipSet's animations count: the game's, minus the
    fade's —`chipset_animation.s`—."""
    return sess.word("ticks") - sess.word("frozen_ticks")


# Water steps every 24 of those ticks, the animated tiles every 6:
# `WATER_FRAMES_SLOW` and `ANIMATED_FRAMES` in rm2k-snes-mapdata's `engine.rs`.
# On the water's period both are in one phase.
WATER = 24

# The case, where it lands, the pad, the pixels walked when it is looked at,
# and the one of those where an animation steps, with its period.
WALKING = (
    # By the pond: the water steps between 50 and 52.
    ("walking-water", PROMENADE, "left", (40, 50, 52, 54), (52, WATER)),
    # Down towards the row of animated tiles: they step at 60. On the
    # water's period, which the pond on the screen steps by too: on the
    # animated tiles' alone the pond came out in any of four phases, as the
    # tester's menus took longer —the greenhouse's group, 2026-12-11—.
    ("walking-animated", PROMENADE, "down", (54, 56, 58, 60), (60, WATER)),
    # On the yard, the camera halfway through its scroll, both ways.
    ("walking-right", YARD, "right", (40, 60, 80), None),
    ("walking-down", YARD, "down", (40, 60, 80), None),
)


@pytest.mark.parametrize("name,where,direction,advances,step", WALKING,
                         ids=[case[0] for case in WALKING])
def test_walking(core, name, where, direction, advances, step):
    """The hero halfway along, with N pixels walked: the walk cycle's
    columns, the speed and the camera in the middle of a scroll, which a
    walk that ends against a wall never shows. The pad is held from the
    first tick the player has control, and the hero moves two pixels a tick
    at the game's speed; the screen shows the loop before, so the hero is
    drawn two pixels behind where the RAM has them."""
    sess = arrived(core, name, where)
    sess.until_control()
    if step:
        # The animation's phase depends on how long the way here took, which
        # the tester's menus change: the walk starts on the tick that makes
        # it step at `step`'s pixels.
        pixels, period = step
        sess.until("the animation's phase",
                   lambda: (animation_ticks(sess) + pixels // 2) % period == 0,
                   period + 1)
    start = (sess.word("hero_x"), sess.word("hero_y"))
    first = sess.tick
    for walked_to in advances:
        sess.run(first + walked_to // 2 - sess.tick, holding=(direction,))
        walked = (abs(sess.word("hero_x") - start[0])
                  + abs(sess.word("hero_y") - start[1]))
        assert walked == walked_to, (
            "holding %s the hero walked %d pixels, and %d were asked for"
            % (direction, walked, walked_to))
        if step and walked_to == step[0]:
            assert animation_ticks(sess) % step[1] == 0, (
                "the animation does not step at %d pixels" % walked_to)
        golden("%s-%d" % (name, walked_to), sess.image(), core)
