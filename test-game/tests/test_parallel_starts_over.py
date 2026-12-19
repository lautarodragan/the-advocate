"""A map's parallel page that goes away and comes back starts over.

RM2k's `Game_Event::RefreshPage` clears the event's interpreter whenever its
active page changes, and a page that comes back from none changes too: so the
page starts again from its first command. Until 2026-12-19 the console did it
only if the event ran another parallel page in between, and otherwise went on
from the middle of the wait it had left.

The hourglass, map 531. Three events with a parallel page each, that waits a
second, counts in one variable, waits another and counts in the next:

* *Noon* has only that page, on 2802, which the Cloud in front of the hero
  turns over.
* *Dusk* has it always, under another that is not parallel, on 2803, which
  the Curtain on his left turns over.
* *Always* has it and nothing else.

And what does not start a page over, for the page stays the active one: the
refresh another event's page asks for, the pause menu, a battle —the Quarrel,
on his right— and a teleport to the same map —the Carpet, two cells behind
him, on the left—. Another map does: the way out is on the right there, and
leads to the detour, whose way back is beside where it leaves the hero.
"""

from battle import Fight, until_the_battle
from play import INSIST, boot, go_to

HOURGLASS, DETOUR = 531, 530
NOON, DUSK, ALWAYS = 3041, 3043, 3045
CLOUD, CURTAIN = 2802, 2803
SECOND = 60
# The ticks a page may take on top of its wait: the refresh that brings it,
# and the command after the wait.
SLACK = 4


def arrive(core):
    sess = boot(core)
    go_to(sess, "Hourglass")
    sess.until("control", lambda: sess.map_() == HOURGLASS and sess.has_control(), 600)
    return sess


def turn_over(sess, switch, side):
    before = sess.switch(switch)
    sess.run(4, holding=(side,))
    for _ in range(INSIST):
        for button in ("a", None):
            sess.run(1, holding=(button,) if button else ())
            if sess.switch(switch) != before:
                return
    raise AssertionError("A to the %s did not turn %d over" % (side, switch))


def counts(sess, page):
    return sess.variable(page), sess.variable(page + 1)


def next_count(sess, page, limit=3 * SECOND):
    """The ticks until one of the page's two variables changes, and which."""
    before = counts(sess, page)
    for tick in range(1, limit):
        sess.run(1)
        now = counts(sess, page)
        if now != before:
            return tick, [a != b for a, b in zip(before, now)].index(True)
    raise AssertionError("%d ticks and the page counted nothing" % limit)


def into_the_second_wait(sess, page, ticks):
    while next_count(sess, page)[1] != 0:
        pass
    sess.run(ticks)


def starts_over(sess, page):
    """From now, its first wait whole and the first count, and the second
    after it."""
    for which in (0, 1):
        ticks, counted = next_count(sess, page)
        assert counted == which, (
            "it did not start over: %d ticks and count %d" % (ticks, counted))
        assert SECOND <= ticks <= SECOND + SLACK, (which, ticks)


def test_with_no_page_in_between(core):
    sess = arrive(core)
    turn_over(sess, CLOUD, "up")
    into_the_second_wait(sess, NOON, 20)
    turn_over(sess, CLOUD, "up")
    before = counts(sess, NOON)
    sess.run(2 * SECOND)
    assert counts(sess, NOON) == before, "its page is not there and it goes on"
    turn_over(sess, CLOUD, "up")
    starts_over(sess, NOON)


def test_with_a_page_that_is_not_parallel_in_between(core):
    sess = arrive(core)
    into_the_second_wait(sess, DUSK, 20)
    turn_over(sess, CURTAIN, "left")
    before = counts(sess, DUSK)
    sess.run(2 * SECOND)
    assert counts(sess, DUSK) == before, "another page is active and it goes on"
    turn_over(sess, CURTAIN, "left")
    starts_over(sess, DUSK)


def goes_on(sess, page, at_most):
    """Its second wait, which it was in, ends with no more than `at_most`
    ticks left, and the first comes after it."""
    ticks, counted = next_count(sess, page)
    assert counted == 1, "the page started over"
    assert ticks <= at_most, "%d ticks left of its wait" % ticks
    ticks, counted = next_count(sess, page)
    assert counted == 0 and SECOND <= ticks <= SECOND + SLACK, (ticks, counted)


def test_another_event_s_refresh_does_not(core):
    sess = arrive(core)
    into_the_second_wait(sess, ALWAYS, 20)
    turn_over(sess, CLOUD, "up")
    turn_over(sess, CURTAIN, "left")
    goes_on(sess, ALWAYS, SECOND - 20)


def test_the_menu_does_not(core):
    sess = arrive(core)
    into_the_second_wait(sess, ALWAYS, 20)
    sess.choose("b")
    sess.screen_up()
    sess.choose("b")
    sess.until_control()
    goes_on(sess, ALWAYS, SECOND - 20)


def test_a_battle_does_not(core):
    sess = arrive(core)
    into_the_second_wait(sess, ALWAYS, 10)
    sess.run(4, holding=("right",))
    for _ in range(INSIST):
        sess.console.hold("a")
        sess.console.run(4)
        sess.console.hold()
        sess.console.run(8)
        if sess.running_a_page() or sess.byte("menu_open"):
            break
    until_the_battle(sess)
    fight = Fight(sess)
    fight.wait("COMMAND")
    fight.play_out()
    fight.close()
    goes_on(sess, ALWAYS, SECOND - 10)


def walk_behind(sess):
    """To between the Carpet and the way out."""
    for _ in range(120):
        sess.run(1, holding=("down",) if sess.cell() != (10, 9) else ())
        if sess.cell() == (10, 9) and not sess.byte("step_left"):
            return
    raise AssertionError("the hero is on %s" % (sess.cell(),))


def press_until(sess, side, done):
    sess.run(4, holding=(side,))
    for _ in range(INSIST):
        sess.press("a")
        if done():
            return
    raise AssertionError("A to the %s did nothing" % side)


def test_a_teleport_to_the_same_map_does_not(core):
    sess = arrive(core)
    walk_behind(sess)
    into_the_second_wait(sess, ALWAYS, 10)
    press_until(sess, "left", lambda: sess.byte("fade"))
    goes_on(sess, ALWAYS, 2 * SECOND)


def test_another_map_does(core):
    sess = arrive(core)
    walk_behind(sess)
    into_the_second_wait(sess, ALWAYS, 10)
    press_until(sess, "right", lambda: sess.map_() == DETOUR or sess.byte("fade"))
    sess.until("the detour", lambda: sess.map_() == DETOUR and sess.has_control(), 600)
    press_until(sess, "right", lambda: sess.byte("fade"))
    sess.until("the hourglass again", lambda: sess.map_() == HOURGLASS, 600)
    ticks, counted = next_count(sess, ALWAYS, 600)
    assert counted == 0, "the page went on where the other visit left it"
