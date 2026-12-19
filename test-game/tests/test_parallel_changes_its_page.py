"""A parallel page that brings another page of its own event stops there.

RM2k refreshes the map before each command, and `Game_Event::RefreshPage`
clears the interpreter of an event that gets another page: the command after
the one that brought it is not run. Until 2026-12-19 the console, which
refreshes at the start of the next frame, ran the page on until it waited or
ended. With no page after the change `RefreshPage` does not clear it, and the
page goes on in both.

The trapdoor, map 552. The Order, on the hero's right, turns 2824, 2826 and
2827 on. With 2824 the first five of these run a page that brings their next
one, and then would count in a variable and walk one cell:

* *Switcher* with a switch, *Ranger* with the last of two, *Counter* with a
  variable, *Porter* with an item, and *Caller* with a common event, that
  counts after it.
* *Faller*, with 2827, turns it off, and gets back the page below.
* *Goner*, with 2826, turns it off and is left with no page.
* *Neighbour* changes the page of the Bystander and not its own, on every tick.

And the Order itself, which is the foreground's and no parallel, brings its own
second page with 2824 and goes on to the other two.
"""

from play import INSIST, boot, go_to

TRAPDOOR = 552
FALL = {  # each one's event, the variable it would count in, and how its page comes
    "Switcher": (0, 3061), "Counter": (1, 3062), "Porter": (2, 3063),
    "Faller": (3, 3065), "Ranger": (4, 3066), "Caller": (5, 3068),
}
GONE, NEIGHBOUR = 3064, 3069
START, FADES, FALLS = 2824, 2826, 2827


def opened(core):
    """Some ticks after the Order, with where each one stood."""
    sess = boot(core)
    go_to(sess, "Trapdoor")
    sess.until("control", lambda: sess.map_() == TRAPDOOR and sess.has_control(), 600)
    at = {name: sess.event(k) for name, (k, _) in FALL.items()}
    sess.run(4, holding=("right",))
    for _ in range(INSIST):
        sess.advance("a")
        sess.advance()
        if sess.switch(START):
            sess.run(60)
            return sess, at
    raise AssertionError("A did not pull the Order")


def test_the_command_after_is_not_run(core):
    sess, at = opened(core)
    assert sess.switch(2825) and sess.switch(2829) and not sess.switch(FALLS)
    assert sess.variable(3060) == 5 and sess.variable(3067) == 1
    went_on = {name: sess.variable(v) for name, (_, v) in FALL.items() if sess.variable(v)}
    assert not went_on, "they counted after their page was gone"
    walked = [name for name, (k, _) in FALL.items() if sess.event(k) != at[name]]
    assert not walked, "they walked after their page was gone"


def test_with_no_page_after_it_goes_on(core):
    sess, _ = opened(core)
    assert not sess.switch(FADES), "Goner's page did not run"
    assert sess.variable(GONE) == 1


def test_another_event_s_page_does_not_stop_it(core):
    sess, _ = opened(core)
    before = sess.variable(NEIGHBOUR)
    sess.run(10)
    assert sess.variable(NEIGHBOUR) == before + 10
