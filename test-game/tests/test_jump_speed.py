"""The hero's jump lasts what its speed says, like the events'.

In RM2k what lowers the arc per frame is `jump_speed[move_speed - 1]` —8, 12,
16, 24, 32, 64 out of a cell's 256— and `Game_Character::Update` reads it
with that frame's speed. So a jump lasts `ceil(256 / s)` frames
counting the landing one, and `remaining_step` is non-zero on all of them
except that one: the first decrement falls on the same frame that sets up the jump.

Until 2026-09-26 the hero used a constant, speed 4's, and the
events already took it from `jump_per_speed`: with `increase_movement_speed` in front
the hero walked at the new speed and jumped in the usual eleven
frames. What is counted here are the ticks with `route_jump` non-zero.

They came from A Blurred Line's suite on 2026-11-29, where they ran on
its maps from test pages; here they are cases of the yard: see
`arrival.py`.
"""

import pytest

from arrival import arrived, hero_speed, ticks_in_the_air, JUMP_PER_SPEED


def frames_in_the_air(sess, cap=200):
    """The consecutive ticks with `route_jump` non-zero, from the first one."""
    in_the_air = 0
    for _ in range(cap):
        sess.run(1)
        if sess.byte("route_jump"):
            in_the_air += 1
        elif in_the_air:
            return in_the_air
    raise AssertionError(
        "in %d ticks the hero %s" % (
            cap, "did not land" if in_the_air
            else "never jumped: the case stopped reproducing"))


@pytest.mark.parametrize("case, speed", [
    ("jump-hero-slow", 1),
    ("jump", 4),
    ("jump-hero-fast", 6),
])
def test_the_heros_jump_lasts_what_its_speed_says(core, case,
                                                  speed):
    sess = arrived(core, case)
    lasts = frames_in_the_air(sess)
    assert hero_speed(sess) == speed, \
        "the route left the hero at speed %d" % hero_speed(sess)
    s = JUMP_PER_SPEED[speed - 1]
    expected = ticks_in_the_air(s)
    assert lasts == expected, (
        "at speed %d the jump lowers %d per frame and in RM2k it is %d ticks in "
        "the air; here it was %d" % (speed, s, expected, lasts))
    assert sess.word("hero_x") == sess.word("tile_x") * 16, \
        "it landed halfway: hero_x = %d with tile_x = %d" % (
            sess.word("hero_x"), sess.word("tile_x"))
