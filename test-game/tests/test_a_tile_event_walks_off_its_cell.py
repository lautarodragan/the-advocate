"""An event drawn with a tile that blocks steps off its own cell.

Of the events on the lower layer drawn with a tile, RM2k takes the passage of
the last one on a cell in place of the map's, but never that of the one that
is asking: `if (self == &ev) continue;`, in EasyRPG's `IsPassableTile`. Until
2026-12-23 the console asked them all, so one whose tile blocks never left
where it was: in The Longing Ribbon a chair shoved out of a door stayed in
it, and the player was locked in.

The storeroom, map 815: a row of trees with one gap, and in it the Crate,
which blocks the hero. The Porter, beside him, pushes it up and to the right:
the first step leaves its own cell, the second the one it has just come to.
Then the hero goes through, which says that the crate's passage went with it.

What its tile blocks still counts against whom it meets: an event on the lower
layer goes under the ones on the hero's, but not one whose own tile blocks the
way it goes —`self_conflict`, in `CheckOrMakeWayEx`—. The Porter pushes a second
crate towards his Mate, who stands beside it, and it stays.
"""

from arrival import guided
from play import INSIST

STOREROOM = 815
MOVED = 3140
# The map's second and third events.
CRATE, AGAINST_THE_MATE = 1, 2
GAP = (10, 6)


def cell(sess, event):
    x0, x1, y0, y1 = sess.console.ram(sess._ram("ev_pos_buf") + 4 * event, 4)
    return x0 | x1 << 8, y0 | y1 << 8


def hero(sess):
    return sess.word("hero_x"), sess.word("hero_y")


def test_the_crate_leaves_the_gap_and_the_hero_goes_through(core):
    sess = guided(core, "Storeroom", STOREROOM)
    sess.until_control()
    sess.run(60, holding=("up",))
    assert hero(sess) == (10 * 16, 7 * 16), "the crate does not block"
    sess.run(40, holding=("down",))
    assert hero(sess)[1] >= 8 * 16
    while hero(sess)[1] > 8 * 16:
        sess.run(1, holding=("up",))
    sess.run(20)
    sess.run(4, holding=("right",))
    for _ in range(INSIST):
        sess.press("a")
        if sess.running_a_page():
            break
    sess.until("the Porter", lambda: sess.switch(MOVED), 240)
    assert cell(sess, CRATE) == (GAP[0] + 1, GAP[1] - 1), (
        "the crate is on %s" % (cell(sess, CRATE),))
    assert cell(sess, AGAINST_THE_MATE) == (15, 9), "it went under the Mate"
    sess.until_control()
    sess.run(120, holding=("up",))
    assert hero(sess)[1] < GAP[1] * 16, "the hero is still below the gap"
