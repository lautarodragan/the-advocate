"""A counter: a common event that draws a variable with two digit
pictures, declared in `[events] counters` and compiled into one opcode.

The parlour's scoreboard, map 46, from the guide —see `parlour.py`—:
talked to, it sets the score, variable 2102, to 99 and shows its two
digits by hand, pictures 2 and 3, as common event 11 would draw them,
which shows the counter. Then two misses of five, each through common
event 11 —twenty branches in RM2k, one `OP_COUNTER` here—: the first
from 99, and the second from 12, which leaves **7 with no tens**, as RM2k
erases the tens picture under ten. Then a black tint, which does not touch
the counter —RM2k 2000's pictures are not tinted—, and a `Teleport` to the
back room, which takes it away: `erase_on_map_change`.

This was A Blurred Line's `counter` of `test_commands_golden.py`, over
Eisen's Fortitude on its map 95, until 2026-11-30; what RPG_RT does there,
measured, is in its task `fortitude-counter-is-not-shown`, in
the-advocate-work.
"""

from rm2k_snes_harness import golden

from parlour import BACK_ROOM, arrive, talk, walk_to

SCORE = 2102
# Ticks after the scoreboard's page starts, the score then, and the name of
# what is looked at: each of the page's one-second waits.
MOMENTS = (
    (30, 99, "counter-99"),
    (90, 94, "counter-94"),
    (150, 7, "counter-7"),
    (210, 7, "counter-7-black"),
)


def test_the_scoreboard_counts_down(core):
    sess = arrive(core)
    walk_to(sess, 17, 11)
    talk(sess)
    start = sess.tick
    for tick, score, name in MOMENTS:
        sess.run(start + tick - sess.tick)
        assert sess.variable(SCORE) == score, (
            "at tick %d the score is %d" % (tick, sess.variable(SCORE)))
        golden(name, sess.image(), core)
    sess.until("in the back room", lambda: sess.map_() == BACK_ROOM
               and sess.has_control(), 600)
    sess.run(10)
    golden("counter-gone", sess.image(), core)
