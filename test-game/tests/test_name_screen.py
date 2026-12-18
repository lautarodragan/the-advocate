"""`EnterHeroName`: RM2k's name screen, typed on with the pad, and the name
it leaves on the actor: in a message, a branch, the menu, the equipment, the
slot screen, a battle, and after loading.

The cases are the tester's "Names". Bram, actor 3, is the one named in all
of them, and Rook, 17, before him in `name-of-two`, so that one of the two
is not the first of the typed names. `name-typed` asks three branches after
the screen: "Fish", "fish" and "Bram", his name in the database.

What RPG_RT does was read on three of its runtimes: the book's research "The
name screen".
"""

import pytest

from rm2k_snes_harness import golden

from play import CONTINUE, pass_title, playing, run_case, tap
from screens import compare, settle
from test_leader_name import shown

LETTERS = 12
COLUMNS, ROWS = 10, 9
DONE = (8, 8)


def keyboard():
    """Where each letter is: (row, column)."""
    at = {" ": (7, 0)}
    for k in range(26):
        at[chr(65 + k)] = (k // 5, k % 5)
        at[chr(97 + k)] = (k // 5, 5 + k % 5)
    for k in range(10):
        at[str(k)] = (6, k)
    return at


KEYBOARD = keyboard()


def opened(sess):
    """Waits until the name screen is up, in frames: it has no ticks."""
    sess.screen_up(600)
    settle(sess)


def typed(sess):
    """What is typed in the window."""
    letters = sess.console.ram(sess.symbol("NM_TEXT") & 0x1FFFF, LETTERS)
    return bytes(letters[:sess.byte("NM_N")]).decode("ascii")


def place(sess):
    return sess.byte("NM_ROW"), sess.byte("NM_COL")


def to_place(sess, row, column):
    """The cursor to that place, by the short way and without wrapping."""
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
    raise AssertionError(f"the cursor did not reach {row, column}: {place(sess)}")


def write(sess, text):
    for letter in text:
        to_place(sess, *KEYBOARD[letter])
        before = len(typed(sess))
        tap(sess, "a")
        assert len(typed(sess)) == min(before + 1, LETTERS)


def done(sess):
    to_place(sess, *DONE)
    tap(sess, "a")


def name(sess, text):
    """The screen from its opening to the page going on."""
    opened(sess)
    write(sess, text)
    done(sess)


def test_the_screen_opens_types_and_gives_the_map_back(core):
    sess = playing(core, "name-typed")
    opened(sess)
    golden("name-opened", sess.image(), core)
    write(sess, "Wr en1")
    assert typed(sess) == "Wr en1"
    compare(sess, "name-typing", core)
    done(sess)
    shown(sess)
    golden("name-in-a-message", sess.image(), core)
    sess.press("a")
    sess.until("the case over", lambda: sess.switch(2480), 300)
    assert sess.variable(2720) == 0


@pytest.mark.parametrize("text, answer",
                         [("Fish", 1), ("fish", 2), ("Bram", 3), ("FISH", 0),
                          ("Fis", 0), ("Fish ", 0)])
def test_a_branch_compares_what_was_typed(core, text, answer):
    """Letter by letter, the case and a last space included; and the
    database's name typed is the database's name."""
    sess = playing(core, "name-typed")
    name(sess, text)
    shown(sess)
    sess.press("a")
    sess.until("the case over", lambda: sess.switch(2480), 300)
    assert sess.variable(2720) == answer


def test_the_arrows_wrap_around_and_stop_on_the_blank_places(core):
    sess = playing(core, "name-typed")
    opened(sess)
    for button, where in [("up", (8, 0)), ("left", (8, 9)), ("left", (8, 7)),
                          ("right", (8, 8)), ("right", (8, 0)),
                          ("down", (0, 0)), ("left", (0, 9)),
                          ("down", (1, 9)), ("right", (1, 0))]:
        tap(sess, button)
        assert place(sess) == where, button
    for row in range(2, 6):
        tap(sess, "down")
    tap(sess, "right")
    assert place(sess) == (5, 1)
    tap(sess, "a")
    assert typed(sess) == " "


def test_a_held_arrow_repeats(core):
    sess = playing(core, "name-typed")
    opened(sess)
    sess.console.hold("right")
    sess.console.run(40)
    sess.console.hold()
    assert sess.byte("NM_COL") > 2


def test_twelve_letters_and_cancel_takes_one(core):
    sess = playing(core, "name-typed")
    opened(sess)
    write(sess, "MMMMMMMMMMMM")
    tap(sess, "a")
    assert typed(sess) == "M" * LETTERS
    compare(sess, "name-full", core)
    tap(sess, "b")
    assert typed(sess) == "M" * (LETTERS - 1)
    for _ in range(LETTERS + 2):
        tap(sess, "b")
    assert typed(sess) == ""
    # Cancel never leaves, not even with nothing to take.
    sess.console.run(60)
    assert sess.byte("menu_open") == 1
    to_place(sess, 0, 0)
    compare(sess, "name-opened", core)


def test_done_with_nothing_puts_the_present_name_and_stays(core):
    sess = playing(core, "name-typed")
    opened(sess)
    done(sess)
    assert typed(sess) == "Bram"
    sess.console.run(30)
    assert sess.byte("menu_open") == 1
    tap(sess, "a")
    shown(sess)
    sess.press("a")
    sess.until("the case over", lambda: sess.switch(2480), 300)
    assert sess.variable(2720) == 3


def test_it_opens_with_the_present_name_if_the_command_says_so(core):
    """The database's the first time; the one just typed, the second."""
    sess = playing(core, "name-there-already")
    opened(sess)
    assert typed(sess) == "Bram"
    compare(sess, "name-there-already", core)
    tap(sess, "b")
    done(sess)
    sess.until("the case over", lambda: sess.switch(2481), 600)
    assert sess.variable(2721) == 2
    sess.until("control", sess.has_control, 300)
    run_case(sess, "name-typed")
    name(sess, "Zed")
    shown(sess)
    sess.press("a")
    sess.until("control", sess.has_control, 300)
    run_case(sess, "name-there-already")
    opened(sess)
    assert typed(sess) == "Zed"


def test_two_actors_and_a_rename_after(core):
    """Each one's letters are their own, and a `ChangeHeroName` after the
    screen is the name from there on, for the branches and for the screen
    opened on it again."""
    sess = playing(core, "name-of-two")
    name(sess, "Quill")
    # The first one's screen closes, and the page opens the second.
    sess.console.run(30)
    name(sess, "Yarrow")
    shown(sess)
    golden("name-of-two", sess.image(), core)
    sess.press("a")
    shown(sess)
    golden("name-of-two-renamed", sess.image(), core)
    sess.choose()                       # in frames: the screen has no ticks
    opened(sess)
    assert typed(sess) == "Bruno"
    assert sess.variable(2722) == 1


def test_the_name_in_the_screens_and_after_loading(core):
    """The slot screen shows the name as it was saved, and the menu the one
    there is now; the loaded page goes on with the letters typed."""
    sess = playing(core, "name-saved")
    try:
        name(sess, "Zoe Wick")
        sess.console.run(30)
        sess.screen_up()
        sess.choose()
        shown(sess)
        golden("name-leads", sess.image(), core)
        # Not `load`, which waits for the control: a page is going on.
        sess.reset()
        pass_title(sess, CONTINUE)
        shown(sess)
        golden("name-loaded", sess.image(), core)
        sess.press("a")
        sess.until("the case over", lambda: sess.switch(2483), 300)
        sess.until("control", sess.has_control, 300)
        sess.choose("b")
        sess.screen_up()
        golden("name-menu", sess.image(), core)
        # The skills and the equipment, the second and third options, of
        # the only member.
        for option, what in ((1, "name-skills"), (1, "name-equipment")):
            for _ in range(option):
                sess.choose("down")
            sess.choose("a")
            sess.choose("a")
            compare(sess, what, core)
            sess.choose("b")
        sess.choose("b")
        sess.until("control", sess.has_control, 300)
        # Another name, not saved: the slot still says the first.
        run_case(sess, "name-saved")
        name(sess, "Al")
        sess.console.run(30)
        sess.screen_up()
        golden("name-slot", sess.image(), core)
    finally:
        sess.console.write_sram(0, bytes(len(sess.console.sram())))


def test_the_name_in_a_battle(core):
    sess = playing(core, "name-in-battle")
    name(sess, "Zoe Wick")
    for _ in range(1200):
        if (sess.byte("menu_open")
                and sess.byte("BA_MODE") == sess.symbol("BA_M_COMMAND")):
            break
        sess.console.run(1)
    else:
        raise AssertionError("the battle did not reach its commands")
    sess.console.run(30)
    compare(sess, "name-in-battle", core)
