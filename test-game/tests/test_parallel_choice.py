"""A `ShowChoice` and an `InputNumber` asked by a parallel: their options
are the parallel's, the answer takes its page on, and the page the
foreground runs meanwhile is as it was.

In RM2k each interpreter hands the window its own choices, and the answer
comes back to it —`SetupChoices`' continuation, `game_interpreter.cpp`—.
Until 2026-12-17 the console read the options' boxes and destinations with
the foreground's code pointer, and moved the foreground's cursor: LISA: The
First's "Exit Game?" showed pieces of other texts and no answer did
anything. A choice with no question before it did not even record whose it
was, so its parallel asked it again every frame.

On the parley, map 170, each case turning on what asks:

* common event 210, switch 2090: "Leave the game?", "Yes" and "No" in the
  question's box, cancel picks "No"; its answer in variable 2300;
* 211, switch 2091: "Tea", "Coffee" and "Water" with no question, and a
  cancel branch; variable 2301;
* 212, switch 2092: a number of three digits into 2302, and 1 into 2303
  after it;
* the map's event 1, switch 2093, a parallel page: "Which way?" and three
  options, which cannot be cancelled; 2304;
* event 2, switch 2094, an autostart page: ten waits of a tenth of a second,
  each counted in 2305, and a choice of its own, 2306. After the third it
  turns 2090 on: the two switches at once would have the common event ask
  before the page starts, since the parallels go first;
* events 3 and 4, 2095 and 2096: they turn 2090, and 2093, off one second
  after they start and on again two seconds later;
* 213, switch 2097: it teleports to the clearing and asks on that frame.
"""

from rm2k_snes_harness import golden

from play import INSIST, choice_ready, playing
from test_input_number import is_open as digits_up

PARLEY, CLEARING = 170, 4
LEAVE, DRINK, NUMBER, AFTER_IT, WAY, COUNTED, OWN, GONE = range(2300, 2308)
LEAVE_SWITCH, WAY_SWITCH = 2090, 2093


def asked(core, case):
    """The case chosen, and its first choice open."""
    sess = playing(core, case)
    sess.until("on the parley", lambda: sess.map_() == PARLEY
               and not sess.byte("fade"), 300)
    return until_open(sess)


def until_open(sess):
    sess.until("the choice open", lambda: options_up(sess), 600)
    return sess


def options_up(sess):
    return (choice_ready(sess)
            and sess.byte("pick_active") == sess.symbol("PICK_CHOICE"))


def mark(sess, option):
    """The cursor on `option`, its line composed."""
    for _ in range(sess.byte("pick_n") * INSIST):
        if sess.byte("pick_sel") == option:
            break
        sess.press("down")
    assert sess.byte("pick_sel") == option
    until_open(sess)


def answer(sess, button="a"):
    sess.press(button)
    sess.until("the window closed", lambda: not sess.byte("pick_active"), 60)


def settled(sess, name, core):
    sess.run(30)
    golden(name, sess.image(), core)


def test_a_common_events_options_are_its_own(core):
    """As drawn, and again after moving the cursor down and up."""
    sess = asked(core, "parallel-choice")
    assert sess.byte("pick_n") == 2
    settled(sess, "parallel-choice", core)
    sess.press("down")
    until_open(sess)
    settled(sess, "parallel-choice-down", core)
    sess.press("up")
    until_open(sess)
    settled(sess, "parallel-choice", core)


def test_a_common_events_options_run_their_own(core):
    for option in (0, 1):
        sess = asked(core, "parallel-choice")
        mark(sess, option)
        answer(sess)
        sess.run(5)
        assert sess.variable(LEAVE) == option + 1
        assert not sess.switch(LEAVE_SWITCH), "the event did not go on"
        sess.run(60)
        assert not sess.byte("msg_open") and sess.has_control(), (
            "it asked again, or the foreground was left with something")


def test_cancel_picks_what_the_data_says(core):
    sess = asked(core, "parallel-choice")
    answer(sess, "b")
    sess.run(5)
    assert sess.variable(LEAVE) == 2, "cancel did not run the No"
    sess.console.run(60)
    assert not sess.byte("menu_open"), "the B also opened the menu"


def test_a_choice_with_no_question(core):
    """Each option, and the cancel branch past them."""
    for option in (0, 1, 2):
        sess = asked(core, "parallel-choice-bare")
        assert sess.byte("pick_n") == 3
        mark(sess, option)
        if option == 2:
            settled(sess, "parallel-choice-bare", core)
        answer(sess)
        sess.run(5)
        assert sess.variable(DRINK) == option + 1
    sess = asked(core, "parallel-choice-bare")
    answer(sess, "b")
    sess.run(5)
    assert sess.variable(DRINK) == 5, "B did not run the cancel branch"


def test_a_maps_parallel_page(core):
    """Its options, each one picked, and B, which picks none here."""
    for option in (0, 1, 2):
        sess = asked(core, "parallel-choice-map")
        assert sess.byte("pick_n") == 3
        if option == 0:
            settled(sess, "parallel-choice-map", core)
            sess.press("b")
            sess.run(10)
            assert options_up(sess), "B closed a choice with no cancel"
        mark(sess, option)
        answer(sess)
        sess.run(5)
        assert sess.variable(WAY) == option + 1
        assert not sess.switch(WAY_SWITCH), "the page did not go on"


def test_a_number(core):
    sess = playing(core, "parallel-number")
    sess.until("the digits", lambda: digits_up(sess), 600)
    for button in ("up", "up", "left", "up"):
        sess.press(button)
        sess.until("the line composed", lambda: digits_up(sess), 60)
    settled(sess, "parallel-number", core)
    answer(sess)
    sess.run(5)
    assert sess.variable(NUMBER) == 12
    assert sess.variable(AFTER_IT) == 1, "the event did not go on"


def test_the_foregrounds_page_goes_on_where_it_was(core):
    """Asked in the middle of a page's waits: the page runs nothing while the
    choice is up, the wait it was in counts and runs out under it —as in
    RPG_RT; until 2026-12-19 it stopped, as in easyrpg-player—, the pad answers
    at once, and the page ends with every step taken once and its own choice
    answered in its own variable."""
    sess = asked(core, "parallel-choice-over-a-page")
    counted = sess.variable(COUNTED)
    assert 0 < counted < 10 and sess.running_a_page(), (
        "the page was not in the middle of its steps: nothing was tested")
    sess.run(60)
    assert sess.variable(COUNTED) == counted, "the page went on underneath"
    assert not sess.word("ev_waiting"), "the wait stopped under the choice"
    answer(sess)
    sess.run(5)
    assert sess.variable(LEAVE) == 1
    # The step it was in is over, and the next one may be too.
    assert sess.variable(COUNTED) in (counted + 1, counted + 2)
    until_open(sess)
    assert sess.variable(COUNTED) == 10, "a step was skipped or repeated"
    mark(sess, 1)
    settled(sess, "parallel-choice-then-the-page", core)
    answer(sess)
    sess.until("the page over", sess.has_control, 120)
    assert sess.variable(OWN) == 2
    assert sess.variable(LEAVE) == 1


def test_two_that_ask_at_once_go_one_after_the_other(core):
    """The first of the common events gets the window, and the other waits
    for it: `CanShowMessage`."""
    sess = asked(core, "parallel-choices-together")
    assert sess.byte("pick_n") == 2, "the second one took the window"
    sess.run(60)
    assert sess.byte("pick_n") == 2 and options_up(sess)
    # The other takes the window on the next frame: there is no moment with
    # no choice to wait for.
    sess.press("a")
    sess.until("the other's", lambda: sess.byte("pick_n") == 3, 60)
    until_open(sess)
    assert sess.variable(LEAVE) == 1
    mark(sess, 1)
    answer(sess)
    sess.run(5)
    assert sess.variable(DRINK) == 2


def test_the_switch_off_with_the_choice_open(core):
    """The window stays and takes the answer, and the event goes on from it
    once its switch is back: `Game_CommonEvent::Update` only stops running
    its interpreter."""
    sess = asked(core, "parallel-choice-switched-off")
    sess.until("the switch off", lambda: not sess.switch(LEAVE_SWITCH), 300)
    sess.run(5)
    assert options_up(sess), "the choice went with the switch"
    answer(sess)
    sess.run(30)
    assert sess.variable(LEAVE) == 0, "it ran with its switch off"
    sess.until("the answer's body", lambda: sess.variable(LEAVE), 300)
    assert sess.variable(LEAVE) == 1


def test_the_page_gone_with_the_choice_open(core):
    """A map's page that stops being the event's loses its interpreter
    —`Game_Event::RefreshPage` clears it—: the answer is nobody's, and the
    page asks from the start when it is back."""
    sess = asked(core, "parallel-choice-page-gone")
    sess.until("the page gone", lambda: not sess.switch(WAY_SWITCH), 300)
    sess.run(5)
    answer(sess)
    sess.until("the page back", lambda: sess.switch(WAY_SWITCH), 300)
    until_open(sess)
    assert sess.variable(WAY) == 0, "the answer ran in a page that was gone"
    mark(sess, 2)
    answer(sess)
    sess.run(5)
    assert sess.variable(WAY) == 3


def test_a_choice_open_when_the_map_changes(core):
    """RM2k closes a parallel's box when the map changes
    —`Game_Interpreter_Map::OnMapChange`—. A common event goes on there past
    the choice with no option run; here it asks again on the new map."""
    sess = playing(core, "parallel-choice-teleports")
    sess.until("on the clearing", lambda: sess.map_() == CLEARING
               and not sess.byte("fade"), 600)
    until_open(sess)
    mark(sess, 1)
    answer(sess)
    sess.run(5)
    assert sess.variable(GONE) == 2
    sess.run(60)
    assert sess.has_control() and not sess.byte("msg_open")
