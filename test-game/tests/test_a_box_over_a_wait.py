"""A box a parallel opens over a page's `Wait` answers at once, and the wait
counts under it.

RPG_RT looks at the pad for the box whatever the foreground's page is doing, and
its wait goes on meanwhile: the page goes on when the wait is over and no box is
up, so a box closed before the wait runs out costs the page nothing. Until
2026-12-19 the console counted the wait first and left: a message was deaf until
it ran out.

The waiting room, map 612, with two Bells above the landing that start it. The Patient's autostart page waits three seconds,
turns the hero to his left and writes 1 in 3126; it waits another one, and writes
2. One second after it starts the Nurse, a parallel page, shows "Next, please.",
or "One moment.", which closes by itself half a second after it is typed, and
writes 1 in 3127.

Seen in RPG_RT, under Wine, with the runtime of 2000 and that of 2015, and with a
choice and a number in the box's place. easyrpg-player stops the wait instead.
"""

from arrival import guided
from play import INSIST, step

WAITING_ROOM = 612
PATIENT, NURSE, STARTED = 3126, 3127, 2887
WAITS_FOR_A, CLOSES_BY_ITSELF = 0, 1
WAIT, SECOND_WAIT, BEFORE_THE_BOX = 180, 60, 60
# What a `\\|` takes, and the letters of the box.
PAUSE, TYPED = 61, 30


def with_the_box_up(core, bell):
    """The box typed whole, and what is left of the page's wait."""
    sess = guided(core, "Waiting room", WAITING_ROOM)
    sess.until_control()
    if bell:
        step(sess, "right", bell)
    sess.run(4, holding=("up",))
    for _ in range(INSIST):
        sess.press("a")
        if sess.switch(STARTED):
            break
    sess.until("the Nurse's box", lambda: sess.map_() == WAITING_ROOM
               and sess.box_up(), 600)
    left = sess.word("ev_waiting")
    assert WAIT - BEFORE_THE_BOX - TYPED <= left <= WAIT - BEFORE_THE_BOX, left
    return sess, left


def until_it_says(sess, value, limit):
    """Ticks until the Patient's page writes `value`."""
    for tick in range(limit + 1):
        if sess.variable(PATIENT) >= value:
            return tick
        sess.run(1)
    raise AssertionError("the page hangs before writing %d" % value)


def ends(sess):
    assert until_it_says(sess, 2, SECOND_WAIT + 4) >= SECOND_WAIT - 4
    sess.until("the page over", sess.has_control, 30)


def test_a_message_closes_in_the_middle_of_a_wait(core):
    sess, left = with_the_box_up(core, WAITS_FOR_A)
    start = sess.tick
    sess.press("a")
    assert not sess.byte("msg_open"), "the box did not close"
    sess.run(1)
    assert sess.variable(NURSE) == 1 and not sess.variable(PATIENT)
    until_it_says(sess, 1, left + 4)
    assert abs(sess.tick - start - left) <= 2, "the wait was not the one it was"
    ends(sess)


def test_the_wait_runs_out_under_the_box(core):
    """And the page goes on as soon as the box closes."""
    sess, left = with_the_box_up(core, WAITS_FOR_A)
    sess.run(left + 60)
    assert sess.box_up() and not sess.word("ev_waiting")
    assert not sess.variable(PATIENT), "the page went on under the box"
    sess.press("a")
    until_it_says(sess, 1, 2)
    ends(sess)


def test_a_message_that_closes_by_itself_does_over_a_wait(core):
    sess, left = with_the_box_up(core, CLOSES_BY_ITSELF)
    start = sess.tick
    sess.until("the box closed", lambda: not sess.byte("msg_open"), PAUSE + 5)
    assert not sess.variable(PATIENT)
    until_it_says(sess, 1, left)
    assert abs(sess.tick - start - left) <= 2, "the wait was not the one it was"
    ends(sess)
