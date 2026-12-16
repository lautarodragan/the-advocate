"""A wide variable that a `ControlVars` sets to a constant: both its words.

A variable is *wide* —two slots, its low and its high word— when the game
compares it with a number sixteen bits do not hold and does nothing else
with it that the ROM would read only the low word of: see `wide` in
`rm2k-snes/events/src/indices.rs`. Ib's clock lock, map 121's "Truant
Seconds Hand", takes five digits into variable 68 and compares them with
72391; and its "Inherited Reset", which the endings call, sets variables 1
to 91 to 0. Until 2026-12-15 that set made 68 narrow, so the branch did not
compile and the lock never opened: see
tasks/ib-the-clock-s-number-lock-is-past-16-bits.md in the-advocate-work.
Now a set to a constant the word holds writes the high word too, the
constant's sign, and leaves the variable wide.

The lock, map 132, from the case `lock`, which lands the hero below it,
facing it:

    "The lock's number?"
    InputNumber: five digits, into variable 2184
    2185 = 1 if 2184 is 72391, else 2
    2184 = 0
    2186 = 1 if 2184 is 65536 or more, else 2

A high word the set forgot would leave 65536 there after the reset.

Seen red with the tools before the change: the page does not compile, and
the digits never open.
"""

from play import playing
from test_input_number import is_open, press

LOCK, OPENED, HIGH = 2184, 2185, 2186
YES, NO = 1, 2
FIVE = 5


def type_in(sess, number):
    """`number` digit by digit, from left to right, and A."""
    press(sess, "right")         # from the last one, right wraps to the first
    for k, digit in enumerate("%0*d" % (FIVE, number)):
        assert sess.byte("pick_sel") == k
        for _ in range(int(digit)):
            press(sess, "up")
        press(sess, "right")
    sess.press("a")


def test_the_lock_opens_and_its_reset_clears_both_words(core):
    sess = playing(core, "lock")
    sess.until("on the lock with control",
               lambda: sess.map_() == 132 and sess.has_control(), 600)
    assert sess.cell() == (10, 7), "the hero is at %s" % (sess.cell(),)
    sess.press("a")
    sess.until("the digits open: the lock's page did not compile",
               lambda: is_open(sess), 300)
    type_in(sess, 72391)
    sess.until("the page ends", sess.has_control, 600)
    assert sess.variable(OPENED) == YES, (
        "72391 did not open the lock: %d" % sess.variable(OPENED))
    assert sess.variable(HIGH) == NO, (
        "after the reset the lock still holds 65536 or more: the set left "
        "the high word")
    assert sess.variable(LOCK) == 0
