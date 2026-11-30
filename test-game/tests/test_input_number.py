"""`InputNumber`: the digits under the message, and the variable they write.

It is the marsh's gate, map 64, event 3, a touch event at its west end:

    "What's the password?"
    InputNumber: six digits, into variable 2426
    if 2426 is 35421: "Fine... come on in." and on to the quarry, map 65
    if not: the hero takes a step back

In RM2k the number goes **in the message window**, on the line below its
text, and the message does not wait for A: A is what enters the number. The
digits start at zero with the cursor on the last one; up and down change the
digit, left and right move the cursor, and both wrap around
(`Window_NumberInput::Update` in easyrpg).

And it covers **comparing against 35421**, which does not fit in a signed
word. The variable is sixteen bits, so the number is stored **saturated**
at 65535: 100957, which is 35421 plus 65536, does not open the gate.

It was A Blurred Line's, in the ports, on the door of its Drust Camp, map
68, until 2026-11-30: no leg of that game reaches it.
"""

from play import boot, go_to

MARSH, QUARRY = 64, 65
THE_GATE = (1, 7)
THE_PASSWORD = 2426
SIX = 6


def is_open(sess):
    """Whether the digits are on screen and the ROM is already watching the
    pad: the window open, the digits' line composed and nothing being
    composed."""
    return (sess.byte("pick_active") == sess.symbol("PICK_NUMBER")
            and sess.byte("msg_open") and sess.byte("pick_cancel")
            and not sess.byte("msg_state"))


def at_the_gate(core):
    """A game that stepped on the gate, with the digits already open."""
    sess = boot(core)
    go_to(sess, "Marsh gate")
    sess.until("control at the gate", sess.has_control, 600)
    assert (sess.map_(), sess.cell()) == (MARSH, (THE_GATE[0] + 1, THE_GATE[1]))
    for _ in range(20):
        sess.advance("left")
    sess.advance()
    sess.until("the digits open: the gate did not trigger, or its page did "
               "not compile", lambda: is_open(sess), 300)
    return sess


def line(sess):
    """What the digits' line says, with the cursor: `> ` and blanks.

    The blank in front of the digits without a cursor is not a space but
    letter 95, a blank as wide as the `>` —`CURSOR_BLANK` in
    `rm2k-snes-text`—: with the variable-width font a space is narrower, and
    the digits would move with the cursor. Here it is read as a space."""
    base = sess._ram("NUMBER_LINE")
    length = sess.console.ram(base, 1)[0]
    letters = sess.console.ram(base + 1, length)
    return "".join(" " if c == 95 else chr(32 + c) for c in letters)


def press(sess, button):
    sess.press(button)
    sess.until("the line composed again", lambda: is_open(sess), 300)


def type_in(sess, number):
    """Enters `number` digit by digit, from left to right, as someone with the
    D-pad would, and presses A."""
    press(sess, "right")         # from the last one, right wraps to the first
    for k, digit in enumerate("%0*d" % (SIX, number)):
        assert sess.byte("pick_sel") == k
        for _ in range(int(digit)):
            press(sess, "up")
        press(sess, "right")
    sess.press("a")


def password(sess):
    return sess.variable(THE_PASSWORD) & 0xFFFF


def test_the_digits_start_at_zero_with_the_cursor_on_the_last(core):
    sess = at_the_gate(core)
    assert sess.byte("pick_n") == SIX
    assert line(sess) == " 0 0 0 0 0>0"
    # Down wraps from 0 to 9, and left moves the cursor.
    press(sess, "down")
    press(sess, "left")
    press(sess, "up")
    assert line(sess) == " 0 0 0 0>1 9"


def test_the_code_opens_the_gate(core):
    sess = at_the_gate(core)
    type_in(sess, 35421)
    assert password(sess) == 35421
    for _ in range(600):
        if sess.map_() == QUARRY:
            break
        if sess.box_up():
            sess.press("a")
        sess.advance()
    assert sess.map_() == QUARRY, (
        "with 35421 the branch did not open the gate: the comparison against "
        "more than 32767 did not compile, or compared something else")


def test_a_number_that_does_not_fit_saturates_and_does_not_open(core):
    sess = at_the_gate(core)
    type_in(sess, 35421 + 65536)
    assert password(sess) == 0xFFFF, (
        "100957 was not saturated at 65535: %d" % password(sess))
    back = (THE_GATE[0] + 1, THE_GATE[1])
    for _ in range(120):
        if sess.map_() != MARSH or sess.cell() == back:
            break
        sess.advance()
    assert sess.map_() == MARSH and sess.cell() == back, (
        "100957 opened the gate, or the hero did not step back: on map %d, "
        "at %s" % (sess.map_(), sess.cell()))
