"""A page that comes right after a route, on the same tick, gives it its
frequency; one that comes right before does not.

RM2k refreshes the map before each command, so the order of the two counts:
`RefreshPage` sets the page's frequency on the event, and `ForceMoveRoute` the
route's. The console refreshes at the start of the next tick, after both, and
until 2026-12-19 a route that had given no command yet always kept its own.

The tollgate, map 571. The Order, on the hero's right, turns 2842 on, sends four
people six cells to the right at frequency 8, and turns 2843 on, all on a tick.
The Return, on his left, brings them back the same way, with the pages and the
route slots they had from the first time.

* *Late*'s page comes with 2843, after the route, at frequency 5.
* *Pacer*'s too, and has a route of its own.
* *Early*'s comes with 2842, before the route: it goes at the route's.
* *Twice* has one with each, at 6 and at 5: the last one is the route's.
"""

from arrival import guided
from play import INSIST
from test_page_under_a_route import a_cell, intervals

TOLLGATE = 571
LATE, PACER, EARLY, TWICE = PEOPLE = range(4)
CELLS = 6
PAID = 2844


def sent(sess, side):
    """The page of who is at `side`, to its end: the ticks each one took from
    a cell to the next."""
    sess.run(4, holding=(side,))
    for _ in range(INSIST):
        sess.press("a")
        if sess.running_a_page():
            break
    walks = {k: [(sess.tick, sess.event(k), None)] for k in PEOPLE}
    for _ in range(1500):
        for k, walk in walks.items():
            if sess.event(k) != walk[-1][1]:
                walk.append((sess.tick, sess.event(k), None))
        if not sess.running_a_page():
            return {k: intervals(walk) for k, walk in walks.items()}
        sess.run(1)
    raise AssertionError("the page does not end: %s" % walks)


def test_the_page_s_frequency_after_the_route_and_the_route_s_after_the_page(core):
    sess = guided(core, "Tollgate", TOLLGATE)
    sess.until_control()
    slow, fast = [a_cell(3, 5)] * (CELLS - 1), [a_cell(3)] * (CELLS - 1)
    want = {LATE: slow, PACER: slow, EARLY: fast, TWICE: slow}
    assert sent(sess, "right") == want
    assert sess.switch(PAID)
    assert sent(sess, "left") == want, "and with the slots they had"
