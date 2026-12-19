"""A page that does not walk by itself, coming under a forced route, brings its
frequency, its facing lock and its layer at once.

RM2k's `Game_Event::RefreshPage` does `SetMoveFrequency`, `SetLayer` and
`SetAnimationType`, which sets the facing lock, whatever the page's movement
type is and whoever is walking; and one that locks the facing turns the event
to its own direction, in the middle of a step too. Until 2026-12-19 the
console did it only for a page with a route of its own, and one without left
what the route and the old page had, for that route and for the next ones.

The milestone, map 550. The Order, on the hero's right, sends five people six
cells across and turns 2820 on half a second later. With 2820

* *Dawdler*'s page has frequency 5 instead of 8,
* *Stiff*'s always faces left, and *Loose*'s no longer always faces up,
* *Sinker*'s is below the hero, and no longer collides with the Post on its
  way.

*Hasty*'s page, at frequency 3, comes in the same tick as their route and
before it: RM2k sets the page up first, so the route goes at its own.

The Whistle, in front of the hero, turns 2820 over, and the Nudge, on his
left, sends Stiff and Loose one cell.

The Bell, behind him, has the Herald, a parallel page, turn 2823 on and send
*Courier* right after, one speed faster and with the facing locked: their page,
which is at 3 where the one before was at 2, comes before the route's first
commands, for a parallel's too.
"""

from play import INSIST, boot, go_to

MILESTONE = 550
DAWDLER, STIFF, LOOSE, SINKER, POST, HASTY = range(6)
COURIER = 9
SENT = {DAWDLER: 1, STIFF: 1, LOOSE: 1, SINKER: 1, HASTY: -1}
CELLS = 6
CHANGES = 2820
UP, RIGHT, DOWN, LEFT = range(4)


def a_cell(speed, frequency=8):
    """The ticks RM2k takes from a cell to the next: the step, and
    `GetMaxStopCountForStep`."""
    return (128 >> speed) + (0 if frequency > 7 else 1 << (9 - frequency))


def arrive(core):
    sess = boot(core)
    go_to(sess, "Milestone")
    sess.until("control", lambda: sess.map_() == MILESTONE and sess.has_control(), 600)
    return sess


def facing(sess, k):
    """Where the event's route slot has it facing. Loose's and Courier's
    pages face up, and that has turned nobody says so with $FF."""
    stride, base = sess.symbol("ROUTE_EV_STRIDE"), sess._ram("route_ev")
    slots = sess.console.ram(base, sess.symbol("ROUTE_EV_MAX") * stride)
    for at in range(0, len(slots), stride):
        if slots[at] == k:
            return UP if slots[at + 8] == 0xFF and k in (LOOSE, COURIER) else slots[at + 8]
    raise AssertionError("event %d has no route slot" % k)


def press(sess, side, done):
    sess.run(4, holding=(side,))
    for _ in range(INSIST):
        sess.advance("a")
        sess.advance()
        if done():
            return
    raise AssertionError("A to the %s did nothing" % side)


def whistle(sess):
    before = sess.switch(CHANGES)
    press(sess, "up", lambda: sess.switch(CHANGES) != before)
    sess.run(2)                 # the refresh comes at the start of the next


def ordered(sess):
    """The Order's page, to its end: for each one, the tick of each cell and
    where they faced on it, and the tick 2820 came on."""
    seen = {k: [(sess.tick, sess.event(k), None)] for k in SENT}
    press(sess, "right", sess.running_a_page)
    changed = None
    for _ in range(1500):
        for k in SENT:
            if sess.event(k) != seen[k][-1][1]:
                seen[k].append((sess.tick, sess.event(k), facing(sess, k)))
        if changed is None and sess.switch(CHANGES):
            changed = sess.tick
        if not sess.running_a_page():
            return seen, changed
        sess.run(1)
    raise AssertionError("the Order does not end: %s" % seen)


def intervals(walk):
    ticks = [t for t, _, _ in walk[1:]]
    return [b - a for a, b in zip(ticks, ticks[1:])]


def after(walk, tick):
    """Where they faced on the cells entered once the page had come."""
    return [face for t, _, face in walk[1:] if t > tick + 2]


def test_its_frequency(core):
    sess = arrive(core)
    seen, _ = ordered(sess)
    went = intervals(seen[DAWDLER])
    assert went[0] == a_cell(3) and went[-3:] == [a_cell(3, 5)] * 3, went
    assert intervals(seen[STIFF]) == [a_cell(3)] * (CELLS - 1)
    # Its page came with the route and not under it.
    assert intervals(seen[HASTY]) == [a_cell(3)] * (CELLS - 1)


def test_its_facing_lock(core):
    sess = arrive(core)
    seen, changed = ordered(sess)
    assert seen[STIFF][1][2] == RIGHT and seen[LOOSE][1][2] == UP
    assert set(after(seen[STIFF], changed)) == {LEFT}, "its page always faces left"
    assert set(after(seen[LOOSE], changed)) == {RIGHT}, "its page turns to where it walks"


def test_it_turns_to_a_locked_page_s_direction_in_the_middle_of_a_step(core):
    sess = arrive(core)
    press(sess, "right", sess.running_a_page)
    sess.until("the page", lambda: sess.switch(CHANGES), 120)
    here = sess.event(STIFF)
    sess.run(2)
    assert sess.event(STIFF) == here, "the step ended: this looks at nothing"
    assert facing(sess, STIFF) == LEFT


def test_its_layer(core):
    sess = arrive(core)
    seen, _ = ordered(sess)
    (x, y), post = seen[SINKER][0][1], sess.event(POST)
    assert post == (x + CELLS - 1, y), "the Post is not in the way"
    assert seen[SINKER][-1][1] == (x + CELLS, y), "it did not go under the Post"


def test_and_it_lasts_for_the_next_route(core):
    """With no route walking when the page comes: each one's slot is still
    theirs, and the next route finds in it what the page brought."""
    sess = arrive(core)
    people = (STIFF, LOOSE)
    start = [sess.event(k) for k in people]
    press(sess, "left", lambda: [sess.event(k) for k in people] != start)
    sess.run(30)
    assert [facing(sess, k) for k in people] == [RIGHT, UP]
    whistle(sess)
    assert [facing(sess, k) for k in people] == [LEFT, UP]
    here = [sess.event(k) for k in people]
    press(sess, "left", lambda: [sess.event(k) for k in people] != here)
    sess.run(30)
    assert [facing(sess, k) for k in people] == [LEFT, RIGHT]


def test_a_parallel_s_route_starts_after_the_page_too(core):
    sess = arrive(core)
    walk = [(sess.tick, sess.event(COURIER), UP)]
    press(sess, "down", lambda: sess.switch(2823))
    for _ in range(200):
        if sess.event(COURIER) != walk[-1][1]:
            walk.append((sess.tick, sess.event(COURIER), facing(sess, COURIER)))
        sess.run(1)
    assert len(walk) == CELLS + 1, walk
    assert intervals(walk)[1:] == [a_cell(4)] * (CELLS - 2), "the page took its speed back"
    assert {face for _, _, face in walk} == {UP}, "the page unlocked its facing"
