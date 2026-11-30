"""`\\V[n]` in a box and in a choice's option, and `\\\\` in a box.

`\\V[n]` is the variable's value, written when the box opens: what easyrpg's
`PendingMessage::DefaultCommandInserter` does, the number in decimal, with
the minus if it is negative and without padding. The tester's
`variable-in-text` leaves 2101 at -1234, 2102 at 0 and 2103 at 7, and
writes them on three lines: stuck to letters, two on one line —with
leading zeros and the `v` in lowercase—, and in the middle of a sentence;
`variable-in-text-written` says the same with the numbers by hand. The
two windows have to be the same image: the number goes where the escape
was and what follows shifts by what the number measures, which is what
the line's length counts.

`choice-with-variable` offers "[Keep \\V[2101] gold]" with 2101 at 1234, as
Frozen World's merchants do, and `choice-with-variable-written` has the
number by hand: the same image again.

`backslash-in-text` writes `HP: 12 \\\\ 34` and, below, `\\\\V[2101] and
\\\\\\\\`: the backslash is drawn, and the letter after it is not an escape.
The window is frozen as a golden, and compared with
`backslash-in-text-blank`, the same box with blanks where the backslashes
are, which has to differ: a refused page leaves no window at all, and one
that dropped the backslash would draw blanks.

In red, with the compiler from before, these pages did not compile. They
were A Blurred Line's `test_variable_in_text.py` and
`test_escapes_in_text.py`, over made-up pages, until 2026-11-29.
"""

from rm2k_snes_harness import MESSAGE_SHOWN, golden

from play import playing


def window(sess, core):
    """The screen with the case's first box —or choice— up, whole. The
    whole screen and not the window's band: on the meadow the box moves to
    the top, out of the hero's way, and the two cases of a pair are played
    the same way to the same place."""
    sess.until("a box up", lambda: sess.byte("msg_open")
               and sess.byte("msg_state") == MESSAGE_SHOWN
               and not sess.byte("msg_upload"), 600)
    sess.run(30)
    return sess.image().convert("RGB")


def differing(a, b):
    return sum(1 for p, q in zip(a.getdata(), b.getdata()) if p != q)


def test_the_variables_value_looks_as_if_written(core):
    with_variables = window(playing(core, "variable-in-text"), core)
    written = window(playing(core, "variable-in-text-written"), core)
    distinct = differing(with_variables, written)
    assert distinct == 0, (
        "the box with \\V does not look like the one written by hand: %d "
        "distinct pixels" % distinct)


def test_a_variable_in_an_option_looks_as_if_written(core):
    with_variable = window(playing(core, "choice-with-variable"), core)
    written = window(playing(core, "choice-with-variable-written"), core)
    distinct = differing(with_variable, written)
    assert distinct == 0, (
        "the option with \\V does not look like the one written by hand: %d "
        "distinct pixels" % distinct)


def test_a_double_backslash_is_drawn(core):
    sess = playing(core, "backslash-in-text")
    drawn = window(sess, core)
    golden("backslash-in-text", sess.image(), core)
    blank = window(playing(core, "backslash-in-text-blank"), core)
    assert differing(drawn, blank) > 0, "the backslashes were drawn as blanks"
