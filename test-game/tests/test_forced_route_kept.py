"""A page that comes under a forced route leaves the route walking, and what
walks by its page afterwards goes at the speed the route left.

RM2k's `Game_Event::SetupFromPage` does not touch a move route in progress:
the forced one ends, and only then the page's own walks, from its start. What
the page does bring at once is its speed and its frequency. Until 2026-12-19
a page with a route of its own wrote it over the forced one, which was lost
halfway, and the `ProceedWithMovement` behind it went on early.

And when the forced route ends, `CancelMoveRoute` puts back the page's
frequency and not its speed: what the route's own 28 and 29 did stays until
another page comes.

The detour, map 530. The Order, on the hero's right, sends four people six
cells across, turns 2800 over half a second later, with
`ProceedWithMovement` after it, and then writes 3040:

* *Strayer* stands still, and with 2800 walks up and down.
* *Waiter* has a route of its own in both pages.
* *Slowed* is as Strayer, its second page at frequency 6.
* *Forewarned* gets its second page, which walks at frequency 3, in the same
  tick as its route and before it: RM2k sets the page up first, so the route
  goes at its own frequency.

The Nudge, on his left, sends Strayer one cell; the Whistle, in front of him,
turns 2800 over; and the Spur, behind him, speeds up *Sprinter*, who walks up
and down at 2, and at 3 with 2800.
"""

from play import INSIST, boot, go_to

DETOUR = 530
STRAYER, WAITER, SLOWED, FOREWARNED, SPRINTER = range(5)
SENT = {STRAYER: 1, WAITER: -1, SLOWED: 1, FOREWARNED: -1}
CELLS = 6
CHANGES = 2800
ARRIVED = 3040


def a_cell(speed, frequency=8):
    """The ticks RM2k takes from a cell to the next: the step, and
    `GetMaxStopCountForStep`."""
    return (128 >> speed) + (0 if frequency > 7 else 1 << (9 - frequency))


def arrive(core):
    sess = boot(core)
    go_to(sess, "Detour")
    sess.until("control", lambda: sess.map_() == DETOUR and sess.has_control(), 600)
    return sess


def press(sess, side, done):
    """A on what stands at `side`, whose page ends on its tick, until it
    shows in `done`."""
    sess.run(4, holding=(side,))
    for _ in range(INSIST):
        sess.press("a")
        for _ in range(8):
            if done():
                return
            sess.run(1)
    raise AssertionError("A to the %s did nothing" % side)


def whistle(sess):
    before = sess.switch(CHANGES)
    sess.run(4, holding=("up",))
    for _ in range(INSIST):
        sess.press("a")
        if sess.switch(CHANGES) != before:
            return
    raise AssertionError("A did not blow the whistle")


def walks(sess, people, done, limit=1500):
    """Each one's cells until `done()`, with the tick it got to each."""
    seen = {k: [(sess.tick, sess.event(k))] for k in people}
    for _ in range(limit):
        if done():
            return seen
        sess.run(1)
        for k in people:
            if sess.event(k) != seen[k][-1][1]:
                seen[k].append((sess.tick, sess.event(k)))
    raise AssertionError("%d ticks and not done: %s" % (limit, seen))


def intervals(walk):
    ticks = [t for t, _ in walk[1:]]
    return [b - a for a, b in zip(ticks, ticks[1:])]


def order(sess):
    """The Order's page, to its end, and where each one went under it."""
    at = {k: sess.event(k) for k in SENT}
    sess.run(4, holding=("right",))
    for _ in range(INSIST):
        sess.advance("a")
        if sess.running_a_page():
            break
        sess.advance()
    seen = walks(sess, SENT, lambda: sess.variable(ARRIVED) == 1)
    assert sess.switch(CHANGES), "the pages did not change"
    return at, seen


def test_the_forced_route_ends_first(core):
    """The page waits for the whole of the four, and each one goes all the
    way along its row."""
    sess = arrive(core)
    at, seen = order(sess)
    for k, way in SENT.items():
        x, y = at[k]
        assert [c for _, c in seen[k]] == [(x + way * n, y) for n in range(CELLS + 1)], (
            "person %d left the route, or the page did not wait for it" % k)


def test_it_goes_on_at_the_new_page_s_frequency(core):
    sess = arrive(core)
    _, seen = order(sess)
    full = a_cell(3)
    assert intervals(seen[STRAYER]) == [full] * (CELLS - 1)
    assert intervals(seen[WAITER]) == [full] * (CELLS - 1)
    slowed = intervals(seen[SLOWED])
    assert slowed[0] == full and slowed[-3:] == [a_cell(3, 6)] * 3, slowed
    # Its page came with the route and not under it.
    assert intervals(seen[FOREWARNED]) == [full] * (CELLS - 1)


def test_and_then_the_page_s_own_walks(core):
    sess = arrive(core)
    at, _ = order(sess)
    own = walks(sess, SENT, lambda: all(
        sess.event(k)[1] != at[k][1] for k in (STRAYER, WAITER, SLOWED, FOREWARNED)), 300)
    for k, way in SENT.items():
        x, y = at[k]
        assert own[k][1][1] == (x + way * CELLS, y + 1), (
            "person %d's page does not walk down from where the route ended" % k)


def test_a_route_that_ended_gives_way_at_once(core):
    """The forced route's slot is still the event's, and its page walks."""
    sess = arrive(core)
    x, y = sess.event(STRAYER)
    press(sess, "left", lambda: sess.event(STRAYER) == (x + 1, y))
    sess.run(60)
    whistle(sess)
    sess.until("its page's walk", lambda: sess.event(STRAYER) == (x + 1, y + 1), 60)


def rhythm(sess, steps=3):
    """The ticks from a cell to the next of Sprinter's own walk, without the
    wait at each end of its column."""
    x, y = sess.event(SPRINTER)
    walk, way, ticks = [], 0, []
    for _ in range(600):
        sess.run(1)
        here = sess.event(SPRINTER)
        if here == (x, y):
            continue
        assert here[0] == x, "it is not its own walk: from %s to %s" % ((x, y), here)
        went, y = here[1] - y, here[1]
        if went == way:
            ticks.append(sess.tick - walk[-1])
        walk.append(sess.tick)
        way = went
        if len(ticks) == steps:
            return ticks
    raise AssertionError("Sprinter does not walk: %s" % ticks)


def test_the_page_s_walk_keeps_the_route_s_speed(core):
    """Two 28 and two steps, and then the page's walk at 4 and not at 2;
    and a new page brings its own speed."""
    sess = arrive(core)
    assert rhythm(sess) == [a_cell(2)] * 3
    x, _ = sess.event(SPRINTER)
    press(sess, "down", lambda: sess.byte("route_freq_op") == 8)
    sess.until("the route's first step", lambda: sess.event(SPRINTER)[0] == x + 1, 80)
    sess.until("and its second", lambda: sess.event(SPRINTER)[0] == x, 40)
    sess.run(a_cell(4))
    assert rhythm(sess) == [a_cell(4)] * 3
    whistle(sess)
    sess.run(a_cell(4) + a_cell(3))
    assert rhythm(sess) == [a_cell(3)] * 3
