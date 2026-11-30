"""A battle animation on the map, `OP_ANIMATION`: its flashes and its
drawing, on the hero and on an event.

Two animations of the database, both drawn with EasyRPG's `Battle/Blow`:

    2, Flare   of screen scope, 28 frames: a cell that sweeps the screen,
               a white flash of the whole screen on frame 2 and red ones
               on frames 21, 23 and 26 —odd and even—, which is what is
               looked at: the console shrinks its drawing to fit the box
    3, Blow    on its target, 24 frames: a cell falling onto it, frames
               7 to 9 empty, and a cell growing from half its size

The cases, from the tester's "Commands", go to the workshop, map 24, where
its Director's page shows them, waited for: `animation` the Flare and
`animation-drawing` the Blow on the hero, `animation-event` the Blow on the
Mover —another path: the hero's place comes from `hero_x`, an event's from
its row—. An empty frame draws nothing: the screen is the map there.

They came from A Blurred Line's suite, in the ports, on 2026-11-29, where
they were the same three with its animations 82 and 78 on its map 6;
`animation` found there that a screen flash with odd frames started on the
phase no page takes.
"""

import pytest

from rm2k_snes_harness import golden

from workshop import arrived, same, until_tick

# The ticks looked at, counted from the arrival.
TICKS = {
    "animation": (4, 15, 29, 45),
    "animation-drawing": (1, 29, 41, 47),
    "animation-event": (11, 29, 41),
}
# A tick on the Blow's empty frames, after its screen flash.
EMPTY = 13


@pytest.mark.parametrize("case", sorted(TICKS))
def test_the_animation_s_frames(core, case):
    sess = arrived(core, case)
    for tick in TICKS[case]:
        until_tick(sess, tick)
        golden("%s-%d" % (case, tick), sess.image(), core)
    sess.until("the page over", sess.has_control, 300)


@pytest.mark.parametrize("case", ("animation-drawing", "animation-event"))
def test_an_empty_frame_draws_nothing(core, case):
    sess = arrived(core, case)
    before = sess.image()
    until_tick(sess, EMPTY)
    assert same(sess.image(), before), (
        "on the Blow's empty frames something is drawn over the map")
