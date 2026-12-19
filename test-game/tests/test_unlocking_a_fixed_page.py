"""A route that unlocks the facing does not unlock a page that fixes it.

RM2k's `SetFacingLocked(false)`, command 27, leaves the facing locked when the
page's animation type fixes the direction, 2 to 4: its steps do not turn it.
Until 2026-12-19 the console unlocked it whatever the page was, and the next
step turned it.

The turnkey, map 593. The Key, on the hero's right, sends six people two cells
to the right, at once. All of them face up:

* *Statue*'s page fixes its graphic, *Sentry*'s only the direction, and
  *Marcher*'s too while it steps in place. They are sent on a 27, and go on
  facing up.
* *Loose*'s page fixes nothing. It is sent on a 26 and a 27, and turns.
* *Turned* is a statue that is turned right and then down after its 27: the
  face commands reach it, and the steps that come next do not.
* *Locked* is sent on a 26 alone, on a page that fixes nothing.

The Bell, behind him, gives *Statue* a page that fixes nothing and *Loose* one
that fixes the direction, with the route slots they have, and sends them on two
cells more: *Statue* turns now, and *Loose*, turned up first, does not.

Seen in RPG_RT, under Wine, as it is here.
"""

from arrival import guided
from play import INSIST
from test_stepping_by_the_page import pose

TURNKEY = 593
PEOPLE = STATUE, SENTRY, MARCHER, LOOSE, TURNED, LOCKED = range(6)
UP, RIGHT, DOWN, LEFT = range(4)
KEY_TURNED, BELL_RUNG = 2863, 2865


def faced_on_the_way(sess, side, done, who):
    """A on what is at `side`, to the end of its page: where each of `who`
    faces from its first step on."""
    from_x = {k: sess.event(k)[0] for k in who}
    sess.run(4, holding=(side,))
    for _ in range(INSIST):
        sess.press("a")
        if sess.running_a_page():
            break
    faced = {k: set() for k in who}
    while not sess.switch(done):
        sess.run(1)
        for k in who:
            if sess.event(k)[0] > from_x[k]:
                faced[k].add(pose(sess, k)[0])
    assert {k: sess.event(k)[0] - x for k, x in from_x.items()} == dict.fromkeys(who, 2)
    return faced


def test_only_a_page_that_turns_is_unlocked(core):
    sess = guided(core, "Turnkey", TURNKEY)
    sess.until_control()
    assert [pose(sess, k)[0] for k in PEOPLE] == [UP] * 6
    assert faced_on_the_way(sess, "right", KEY_TURNED, PEOPLE) == {
        STATUE: {UP}, SENTRY: {UP}, MARCHER: {UP}, LOOSE: {RIGHT},
        TURNED: {DOWN}, LOCKED: {UP}}
    assert faced_on_the_way(sess, "up", BELL_RUNG, (STATUE, LOOSE)) == {
        STATUE: {RIGHT}, LOOSE: {UP}}
