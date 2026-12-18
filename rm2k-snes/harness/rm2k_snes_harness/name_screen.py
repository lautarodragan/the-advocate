"""Typing on the name screen, `EnterHeroName`, with the pad.

Any session will do: what is asked of it is `byte`, `symbol` and
`console`. Everything goes in hardware frames, because the screen has no
ticks. The keyboard is the converter's, `name_screen.rs` in
`rm2k-snes-screens`, written here again on purpose: what a test types is what
a player reads on the screen, not what the ROM says each place is.
"""

LETTERS = 12
DONE = (8, 8)


def _keyboard():
    at = {" ": (7, 0)}
    for k in range(26):
        at[chr(ord("A") + k)] = (k // 5, k % 5)
        at[chr(ord("a") + k)] = (k // 5, 5 + k % 5)
    for k in range(10):
        at[str(k)] = (6, k)
    return at


# Where each letter is, (row, column).
KEYBOARD = _keyboard()


def tap(sess, button):
    """Two frames held and two let go."""
    sess.console.hold(button)
    sess.console.run(2)
    sess.console.hold()
    sess.console.run(2)


def opened(sess, frames=600):
    """Frames until the screen is up with its text whole."""
    for _ in range(frames):
        if (sess.byte("menu_open") and sess.byte("TL_IDLE_DONE")
                and not sess.byte("TL_UP_N")
                and not sess.byte("TL_MAP_DIRTY")):
            sess.console.run(10)
            return
        sess.console.run(1)
    raise AssertionError("the name screen did not open in %d frames" % frames)


def typed(sess):
    """What is typed in the window."""
    letters = sess.console.ram(sess.symbol("NM_TEXT") & 0x1FFFF, LETTERS)
    return bytes(letters[:sess.byte("NM_N")]).decode("ascii")


def place(sess):
    """Where the keyboard's cursor is, (row, column)."""
    return sess.byte("NM_ROW"), sess.byte("NM_COL")


def to_place(sess, row, column):
    """The cursor there, without wrapping around."""
    for _ in range(60):
        at_row, at_column = place(sess)
        if (at_row, at_column) == (row, column):
            return
        if at_row > row:
            tap(sess, "up")
        elif at_column != column:
            tap(sess, "right" if at_column < column else "left")
        else:
            tap(sess, "down")
    raise AssertionError("the cursor did not reach %s: it is at %s"
                         % ((row, column), place(sess)))


def write(sess, text):
    """Each letter of `text`, after what there is."""
    for letter in text:
        to_place(sess, *KEYBOARD[letter])
        before = len(typed(sess))
        tap(sess, "a")
        assert len(typed(sess)) == min(before + 1, LETTERS), (
            "%r was not typed: there is %r" % (letter, typed(sess)))


def done(sess):
    to_place(sess, *DONE)
    tap(sess, "a")


def name(sess, text):
    """From the screen opening to the page going on."""
    opened(sess)
    write(sess, text)
    done(sess)
