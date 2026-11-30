"""The timer: running, with its digits on screen, reaching zero, and set
from a variable.

The timer's digits are the one number the console draws on the map, so
what they show is looked at in goldens; what the ROM holds, `timer_sec`
and `timer_active`, is read beside them. The cases, from the tester's
"Commands", go to the workshop, map 24:

    timer            ten minutes, started and shown
    timer-zero       one second, started and shown
    timer-variable   a minute started; a fifth of a second after, its
                     seconds left into variable 2230, minus 25, and the
                     timer set from 2230

The timer that reaches zero goes off on the tick after its last second
and never shows 00:00, as RPG_RT does: measured against it with Wine on
2026-09-29, in A Blurred Line. They came from its suite, in the ports, on
2026-11-29, where they were `timer`, `timer-zero` and `vars` on its map 6.
"""

from rm2k_snes_harness import golden

from workshop import arrived, until_tick


def test_ten_minutes_running(core):
    sess = arrived(core, "timer")
    sess.until("the timer running", lambda: sess.byte("timer_active"), 60)
    # Its digits are drawn on the tick after.
    sess.advance()
    golden("timer-start", sess.image(), core)
    start = sess.word("timer_sec")
    assert start in (600, 599), "the timer starts at %d" % start
    until_tick(sess, sess.tick + 125)
    assert sess.word("timer_sec") == start - 2, (
        "two seconds on, the timer is at %d" % sess.word("timer_sec"))
    golden("timer-two-seconds-on", sess.image(), core)


def test_one_second_goes_off_without_showing_zero(core):
    sess = arrived(core, "timer-zero")
    sess.until("the timer running", lambda: sess.byte("timer_active"), 60)
    sess.advance()
    golden("timer-zero-running", sess.image(), core)
    shown = []
    for _ in range(120):
        sess.advance()
        if not sess.byte("timer_active"):
            break
        shown.append(sess.word("timer_sec"))
    else:
        raise AssertionError("the timer of one second did not go off")
    assert 0 not in shown, "the timer ran at zero for %d ticks" % shown.count(0)
    # The tick it goes off still shows the frame before: 00:01, not 00:00.
    golden("timer-zero-last", sess.image(), core)
    sess.advance()
    golden("timer-zero-gone", sess.image(), core)


def test_the_timer_set_from_a_variable(core):
    sess = arrived(core, "timer-variable")
    sess.until("the case over", lambda: sess.switch(1401), 120)
    assert sess.variable(2230) == 35, (
        "a minute less a fifth of a second, minus 25, gave %d"
        % sess.variable(2230))
    assert sess.word("timer_sec") == 35, (
        "the timer is at %d and not at the variable's 35"
        % sess.word("timer_sec"))
    sess.run(2)
    golden("timer-from-variable", sess.image(), core)
