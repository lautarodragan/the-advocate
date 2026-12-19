"""A route forced on an event goes at the speed of the event's current page.

RM2k's `SetupFromPage` sets the speed with every new page, and a forced move
route neither brings one nor puts one back: it walks at the one there is,
which a route's own 28 and 29 change until the next page. Until 2026-12-19
the ROM gave the route the speed of the page the map loads with, 3 to an
event without a graphic, and a page that came while the event had a route
slot changed nothing.

The racetrack, map 500. The Whistle, in front of the hero, turns 2770 over;
the Order, on his right, sends every runner four cells east, and the Recall,
on his left, four cells back:

* *Quickens* has two pages that differ in their speed alone, 2 and 4.
* *Slows* changes its drawing too, from 5 to 3.
* *Unseen* draws nothing, at 5.
* *Steady* has one page, at 3, and the Order's route raises it to 4 first.

What is measured is the ticks from each cell to the next.
"""

from play import boot, go_to

RACETRACK = 500
QUICKENS, SLOWS, UNSEEN, STEADY = RUNNERS = range(4)
RACE = 2770
CELLS = 4


def a_cell(speed):
    """The ticks RM2k takes to walk a cell at `speed`."""
    return 128 >> speed


def arrive(core):
    sess = boot(core)
    go_to(sess, "Racetrack")
    sess.until("control", lambda: sess.map_() == RACETRACK and sess.has_control(), 600)
    return sess


def send(sess, side):
    """A on the lever at `side`, and each runner's ticks from one cell to the
    next until all have walked the four."""
    start = now = {k: sess.event(k) for k in RUNNERS}
    changes = {k: [] for k in RUNNERS}
    sess.run(4, holding=(side,))
    began = None
    for tick in range(900):
        # A until someone moves: a press can be lost.
        sess.run(1, holding=("a",) if began is None and tick % 16 < 4 else ())
        for k in RUNNERS:
            cell = sess.event(k)
            if cell != now[k]:
                changes[k].append(tick)
                now = {**now, k: cell}
        if began is None and any(changes.values()):
            began = tick
        if all(len(c) == CELLS for c in changes.values()):
            break
    assert all(abs(now[k][0] - start[k][0]) == CELLS for k in RUNNERS), (
        "they did not walk %d cells: from %s to %s" % (CELLS, start, now))
    # The last step, to its end.
    sess.run(a_cell(1))
    return {k: [b - a for a, b in zip(c, c[1:])] for k, c in changes.items()}


def whistle(sess):
    before = sess.switch(RACE)
    sess.run(4, holding=("up",))
    for _ in range(6):
        sess.press("a")
        if sess.switch(RACE) != before:
            break
    assert sess.switch(RACE) != before, "A did not blow the whistle"
    sess.run(4)


def at_speeds(quickens, slows, unseen, steady):
    return {k: [a_cell(s)] * (CELLS - 1)
            for k, s in zip(RUNNERS, (quickens, slows, unseen, steady))}


def test_a_first_route_goes_at_the_current_page_s_speed(core):
    sess = arrive(core)
    whistle(sess)
    assert send(sess, "right") == at_speeds(4, 3, 5, 4)


def test_a_new_page_s_speed_reaches_who_had_a_route(core):
    sess = arrive(core)
    assert send(sess, "right") == at_speeds(2, 5, 5, 4)
    whistle(sess)
    # Steady has no new page: it keeps the speed its route raised.
    assert send(sess, "left") == at_speeds(4, 3, 5, 4)
    whistle(sess)
    assert send(sess, "right") == at_speeds(2, 5, 5, 5)
