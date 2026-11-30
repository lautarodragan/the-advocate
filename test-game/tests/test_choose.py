"""`ShowChoice`: the options, the cursor and where each one jumps.

The parlour, map 46, from the guide —see `parlour.py`—:

* **the staff door** asks "Should I knock?" with "Yes" and "No"
  in the question's box, and `cancel_type` 2: B chooses "No". "Yes" says
  something and turns switch 2040 on, which is what makes the branch that
  ran checkable from outside; "No" only says something;
* **the barber** asks two questions as the options, with `cancel_type` 4:
  past the two, so B runs neither —`choice_result` is 3, no
  `ShowChoiceOption` has that index, and `CommandOptionGeneric` skips
  them all—, and the page ends there;
* **the dreamer** asks for one of four dreams, with the editor's "cancel
  branch": `cancel_type` 5, and its body a `ShowChoiceOption` with index
  4 the window does not show —`GetChoices(4)`—, so B runs it. Then a
  choice of two with its branch past the second option. Each body writes
  its index plus one: variable 2100 the first choice, 2101 the second.

What matters about the cursor is which branch each option jumps to, and
that is not a pixel, so these look at switches and variables; how the
window looks is `test_message_window.py`'s and `test_arrow_and_bar.py`'s.

These were A Blurred Line's `test_choose.py`: Talan's Insta-Shave on map 7
—the choice taro found dead on 2026-09-07—, the shop of its map 348, and
a test page, `choose-cancel-branch`, after The Book of Three's "All Five
Dreams" and Sunset's choices of two, until 2026-11-30.
"""

from parlour import arrive, talk, walk_to

USED = 2040
FIRST, SECOND = 2100, 2101
DOOR, BARBER, DREAMER = (3, 4), (6, 4), (9, 4)


def is_open(sess):
    """The choice on screen and ready for someone to choose: `PICK_CHOICE`
    and the box typed whole. While the question is typed `pick_active` is
    `PICK_ASKING`, and the ROM does not look at the pad, as RM2k."""
    return (sess.byte("pick_active") == sess.symbol("PICK_CHOICE")
            and sess.box_up())


def until_open(sess, limit=600):
    """Through the boxes before the choice, A on each once it is whole,
    until the choice is open."""
    for _ in range(limit):
        if is_open(sess):
            return sess
        if sess.box_up() and not sess.byte("pick_active"):
            sess.press("a")
        else:
            sess.advance()
    raise AssertionError("the choice did not open")


def asking(core, where):
    sess = arrive(core)
    walk_to(sess, *where)
    talk(sess)
    return until_open(sess)


def to_the_end(sess, limit=600):
    """Closes whatever box the branch shows, until the page ends."""
    for _ in range(limit):
        if not sess.running_a_page():
            return sess
        if sess.box_up():
            sess.press("a")
        else:
            sess.advance()
    raise AssertionError("the page did not end")


def test_the_choice_opens_with_the_cursor_on_the_first(core):
    sess = asking(core, DOOR)
    assert sess.byte("pick_n") == 2, "it did not read the two options"
    assert sess.byte("pick_sel") == 0, (
        "the cursor does not start on the first option, like "
        "`Window_Selectable`")


def test_a_chooses_the_marked_one(core):
    sess = asking(core, DOOR)
    sess.press("a")
    to_the_end(sess)
    assert sess.switch(USED), "the branch of the marked option did not run"


def test_down_moves_the_cursor_and_chooses_the_other(core):
    sess = asking(core, DOOR)
    sess.press("down")
    assert sess.byte("pick_sel") == 1, "down did not move the cursor"
    sess.press("a")
    to_the_end(sess)
    assert not sess.switch(USED), (
        "it chose the first option with the cursor on the second")


def test_the_cursor_wraps_around(core):
    """Up from the first goes to the last, which is `column_max` at one."""
    sess = asking(core, DOOR)
    sess.press("up")
    assert sess.byte("pick_sel") == 1, "up did not wrap around"
    sess.press("down")
    assert sess.byte("pick_sel") == 0, "down did not wrap around"


def test_cancel_chooses_what_the_data_says(core):
    """`cancel_type` 2: B chooses option 1, the "No". It is
    `choice_result = GetChoiceCancelType() - 1` of `Window_Message`."""
    sess = asking(core, DOOR)
    assert sess.byte("pick_cancel") == 2, (
        "it did not read the data's `cancel_type`")
    sess.press("b")
    to_the_end(sess)
    assert not sess.switch(USED), "cancel ran the wrong branch"


def test_cancel_to_a_missing_option_runs_none(core):
    """`cancel_type` 4 with two options: B runs none and the page ends."""
    sess = asking(core, BARBER)
    assert sess.byte("pick_cancel") == 3 and sess.byte("pick_n") == 2, (
        "cancel has to land after the two options")
    sess.press("b")
    sess.run(60)
    assert not sess.running_a_page(), "the page did not end"
    assert not sess.byte("msg_open"), "something was left open: an option ran"


def choose_in(sess, *buttons):
    """The buttons on the open choice, and then until the next choice is
    open or the page ends."""
    for button in buttons:
        sess.press(button)
    for _ in range(600):
        if is_open(sess) or not sess.running_a_page():
            return sess
        if sess.box_up() and not sess.byte("pick_active"):
            sess.press("a")
        else:
            sess.advance()
    raise AssertionError(
        "after choosing, the page neither ended nor asked again")


def test_the_cancel_branch_is_not_an_option(core):
    """The window shows the four dreams, and the cursor wraps among them."""
    sess = asking(core, DREAMER)
    assert sess.byte("pick_n") == 4, "the cancel branch became a fifth line"
    sess.press("up")
    assert sess.byte("pick_sel") == 3, (
        "up from the first did not wrap to the fourth")


def test_cancel_runs_the_cancel_branch(core):
    sess = asking(core, DREAMER)
    choose_in(sess, "b")
    assert sess.variable(FIRST) == 5, "B did not run the cancel branch"
    # The choice of two, with the branch past its second option.
    assert sess.byte("pick_n") == 2
    choose_in(sess, "b")
    assert sess.variable(SECOND) == 5, (
        "B did not run the two's cancel branch")
    sess.run(60)
    assert not sess.running_a_page(), "the page did not end"


def test_the_options_before_the_branch_still_run_theirs(core):
    sess = asking(core, DREAMER)
    choose_in(sess, "up", "a")
    assert sess.variable(FIRST) == 4, "the fourth dream did not run its own"
    choose_in(sess, "down", "a")
    assert sess.variable(SECOND) == 2, "the second option ran the branch"
    sess.run(60)
    assert not sess.running_a_page(), "the page did not end"
