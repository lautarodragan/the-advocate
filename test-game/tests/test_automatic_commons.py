"""An automatic common event starts on the frame its switch is turned on, no
matter who turns it: `common_start` and `common_waiting`, in
`runtime/common_events.s`, which since 2026-12-25 read the switches only when
something changed.

The Sexton, common event 872, is the automatic one, on switch 3190: he turns it
off and 3191 on. The tester's cases call him from a page, from the hero's route
once no page is running, and from a parallel page, the Rope on the belfry; and
`sexton-saved` saves the game in the middle of the page that called him. The way
the player calls one, an item, is the Way Home, which most tests of this suite
use.

**What is right is what the ROM does looking on every frame**, which is what it
did before: the same case is played again with `common_none` put to zero before
every tick, and both have to go through the same switches on the same ticks.
"""

import pytest

from play import forget_saves, load, playing

CALLED, CAME = 3190, 3191
CASES = ["sexton-by-a-page", "sexton-by-a-route", "sexton-by-a-parallel"]


def story(core, case, looking):
    """What each tick leaves, until the Sexton has come and a while after: his
    two switches and whether a page is running. `looking`, with the switches
    read on every one."""
    sess = playing(core, case)
    ticks, rested = [], False
    for _ in range(400):
        if looking:
            sess.put_byte("common_none", 0)
        elif sess.byte("common_none"):
            rested = True
        sess.run(1)
        ticks.append((sess.switch(CALLED), sess.switch(CAME),
                      bool(sess.byte("ev_active"))))
        if len(ticks) > 20 and ticks[-20][1]:
            break
    assert ticks[-1][1], "%s: the Sexton did not come" % case
    assert looking or rested, "the switches were read on every tick"
    return ticks


@pytest.mark.parametrize("case", CASES)
def test_he_comes_on_the_tick_he_is_called(core, case):
    assert story(core, case, False) == story(core, case, True)


def test_called_in_a_saved_page_he_comes_after_loading(core):
    """The page turns his switch on, saves and turns 3191 off: loaded, it goes
    on, and he comes when it ends."""
    sess = playing(core, "sexton-saved")
    try:
        sess.screen_up()
        sess.choose()                   # the first slot
        sess.until("the Sexton", lambda: sess.switch(CAME), 600)
        load(sess)
        sess.until("the Sexton, after loading", lambda: sess.switch(CAME), 60)
        assert not sess.switch(CALLED)
    finally:
        forget_saves(sess)
