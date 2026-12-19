"""A page's own route goes on after a forced one as it was: where it was, and
retrying a blocked step if it did.

In RM2k each route carries its own `skippable`, and the page's is the page's.
Until 2026-12-19 the console turned "skip what is blocked" on for the forced
route and left it on when it ended, so the page's went on to its next
command. And it started over from its first command, where RM2k keeps
`original_move_route_index`: a round was walked from another cell on each time
its event was spoken to, and a route that does not repeat, again.

The turnstile, map 551. *Balker* pushes up against a Post and would then walk
right, and *Slipper*, against the top edge, skips it and paces. *Newcomer*
stands under another Post, and gets a page as Balker's with 2820. *Pilgrim*
walks a round of eight cells, *Regular* another, in two pages with the same
commands, the second with 2820, and *Settler* two to the right, once. The
Order, on the hero's right, turns the six to the left and then down, and 2820
on while Newcomer and Regular are at it; the Whistle, in front of him, turns
2820 over.
"""

from play import INSIST, boot, go_to

TURNSTILE = 551
BALKER, _, SLIPPER, NEWCOMER = range(4)
PILGRIM, SETTLER, REGULAR = 7, 8, 9
CHANGES = 2820
UP, RIGHT, DOWN, LEFT = range(4)
# Long enough for the forced routes to end and for a page's route to walk
# more than one lap.
A_WHILE = 240


def arrive(core):
    sess = boot(core)
    go_to(sess, "Turnstile")
    sess.until("control", lambda: sess.map_() == TURNSTILE and sess.has_control(), 600)
    sess.run(8)                 # and everyone pushes
    return sess


def slot(sess, k):
    stride, base = sess.symbol("ROUTE_EV_STRIDE"), sess._ram("route_ev")
    slots = sess.console.ram(base, sess.symbol("ROUTE_EV_MAX") * stride)
    for at in range(0, len(slots), stride):
        if slots[at] == k:
            return slots[at:at + stride]
    raise AssertionError("event %d has no route slot" % k)


def facing(sess, k):
    return slot(sess, k)[8]


def press(sess, side, done):
    sess.run(4, holding=(side,))
    for _ in range(INSIST):
        sess.advance("a")
        sess.advance()
        if done():
            return
    raise AssertionError("A to the %s did nothing" % side)


def cells(sess, k, ticks=A_WHILE):
    seen = {sess.event(k)}
    for _ in range(ticks):
        sess.run(1)
        seen.add(sess.event(k))
    return seen


def paces(sess, k):
    """Along its row, between some cell and the next."""
    seen = cells(sess, k)
    return len(seen) == 2 and len({y for _, y in seen}) == 1


def order(sess):
    """Until Balker has been turned, which is the forced route's."""
    assert facing(sess, BALKER) == UP
    press(sess, "right", lambda: facing(sess, BALKER) != UP)


def test_before_any_forced_route(core):
    sess = arrive(core)
    x, y = sess.event(BALKER)
    assert cells(sess, BALKER) == {(x, y)}
    assert paces(sess, SLIPPER)


def test_it_goes_back_to_retrying(core):
    sess = arrive(core)
    here = sess.event(BALKER)
    order(sess)
    assert cells(sess, BALKER) == {here}, "it went on to its next command"
    assert facing(sess, BALKER) == UP, "its page's route did not come back"


def test_and_one_that_skips_goes_back_to_skipping(core):
    sess = arrive(core)
    order(sess)
    sess.run(60)
    assert paces(sess, SLIPPER), cells(sess, SLIPPER)


def test_a_page_that_came_under_it(core):
    sess = arrive(core)
    here = sess.event(NEWCOMER)
    order(sess)
    sess.until("its page", lambda: sess.switch(CHANGES), 120)
    assert slot(sess, NEWCOMER)[18] & 1 == 0, "the forced route is over: this looks at nothing"
    assert cells(sess, NEWCOMER) == {here}
    assert facing(sess, NEWCOMER) == UP


def test_a_page_that_comes_after_it(core):
    """The slot is still Newcomer's, with the forced route's flags."""
    sess = arrive(core)
    here = sess.event(NEWCOMER)
    order(sess)
    sess.run(120)
    press(sess, "up", lambda: not sess.switch(CHANGES))
    sess.run(30)
    press(sess, "up", lambda: sess.switch(CHANGES))
    assert cells(sess, NEWCOMER) == {here}


def test_a_round_goes_on_where_it_was(core):
    """With the Order in the middle of each side of it."""
    sess = arrive(core)
    x, y = sess.event(PILGRIM)
    lap = 8 * 16
    around = cells(sess, PILGRIM, lap)
    assert len(around) == 8
    for ticks in (20, lap // 2):
        sess.run(ticks)
        press(sess, "right", lambda: facing(sess, SLIPPER) == 2 or facing(sess, BALKER) != UP)
        assert cells(sess, PILGRIM, 2 * lap) == around, "the round moved"


def test_and_in_a_page_with_the_same_commands_that_came_under_it(core):
    sess = arrive(core)
    lap = 8 * 16
    around = cells(sess, REGULAR, lap)
    assert len(around) == 8
    sess.run(20)
    order(sess)
    sess.until("its page", lambda: sess.switch(CHANGES), 120)
    assert slot(sess, REGULAR)[18] & 1 == 0, "the forced route is over: this looks at nothing"
    assert cells(sess, REGULAR, 2 * lap) == around, "the round moved"


def test_one_that_was_over_stays_over(core):
    sess = arrive(core)
    sess.run(60)
    there = sess.event(SETTLER)
    order(sess)
    assert cells(sess, SETTLER) == {there}, "it walked its route again"
    assert facing(sess, SETTLER) == DOWN
