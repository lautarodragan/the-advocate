"""The mill: a switch panel that starts and stops the millstone.

Two of the runtime's branches that only assemble when the game has the
content, and that A Blurred Line's real maps had and the test game did
not —`tasks/the-test-game-lacks-content-abl-s-runtime-branches-need.md` in
the-advocate-work—:

* **a parallel common event** (`COMPAR_N > 0`, `compar_tick` in
  `runtime/common_events.s`): RM2k runs it every frame while its switch is
  on, from where it left off. Common event 7, "Millstone", adds one to
  variable 2000 and waits half a second, on switch 2000; with the switch
  off it freezes, and turned on again it goes on. A Blurred Line's
  `test_parallel_commons.py` asks the same of its 1, `TalanLateForWork`,
  and stays, as a test of its real content;
* **a still event drawn into the background** (`posed_stills`,
  `runtime/posed.s`): the panel, event 1 at (10, 5), is drawn with the
  Exterior's upper tile 40, a panel with a cross, and its second page, on
  switch 2000, with 34; on a map of `[graphics] baked_events` Wally draws it
  into the background, a block per pose, and the console rewrites its cell
  when the page changes. A Blurred Line's Delcentric pumps and factory
  scene found its bugs, and stay.

The panel's two pages are what the player does: A on it turns the switch
on, A again off. The guide's "Mill" leaves the hero at (9, 5), left of the
panel and facing it, so that their head does not cover it; the miller at
(13, 6) says how many turns there were.
"""

from rm2k_snes_harness import golden

from play import boot, go_to

MILL = 19
LANDING = (9, 5)
# The millstone's switch and the variable of its turns.
MILLSTONE = 2000
# Half a second a turn: 30 frames, and a tick is a frame here.
TICKS_PER_TURN = 30


def at_the_mill(core):
    sess = boot(core)
    go_to(sess, "Mill")
    sess.until("control", sess.has_control, 300)
    assert sess.map_() == MILL and sess.cell() == LANDING
    return sess


def press_the_panel(sess):
    """A on the panel, until its switch flips: its page is one command, done
    within the press, so that is what says the press was taken —a press
    can be lost, and one more would flip it back—."""
    before = sess.switch(MILLSTONE)
    for _ in range(6):
        sess.press("a")
        if sess.switch(MILLSTONE) != before:
            break
    else:
        raise AssertionError("A on the panel did not flip switch %d" % MILLSTONE)
    sess.until("control", sess.has_control, 300)


def turns(sess):
    return sess.variable(MILLSTONE)


def test_the_panel_is_drawn_into_the_background(core):
    sess = at_the_mill(core)
    assert sess.word("POSED_N") == 1, (
        "the mill has one still event that changes pose, and the ROM drew "
        "%d into the background" % sess.word("POSED_N"))
    sess.run(2)
    golden("mill-panel-off", sess.image(), core)
    press_the_panel(sess)
    sess.run(2)
    golden("mill-panel-on", sess.image(), core)
    press_the_panel(sess)
    sess.run(2)
    golden("mill-panel-off", sess.image(), core)


def test_the_millstone_turns_while_its_switch_is_on(core):
    sess = at_the_mill(core)
    sess.run(3 * TICKS_PER_TURN)
    assert turns(sess) == 0, "the millstone turned with its switch off"
    press_the_panel(sess)
    assert sess.switch(MILLSTONE)
    sess.run(4 * TICKS_PER_TURN)
    assert 3 <= turns(sess) <= 5, (
        "in four half seconds with its switch on the millstone turned %d "
        "times" % turns(sess))


def test_switched_off_it_freezes_and_resumes(core):
    sess = at_the_mill(core)
    press_the_panel(sess)
    sess.run(3 * TICKS_PER_TURN)
    press_the_panel(sess)
    assert not sess.switch(MILLSTONE)
    frozen = turns(sess)
    assert frozen > 0
    sess.run(4 * TICKS_PER_TURN)
    assert turns(sess) == frozen, (
        "with its switch off the millstone went from %d to %d turns"
        % (frozen, turns(sess)))
    press_the_panel(sess)
    sess.run(2 * TICKS_PER_TURN)
    assert turns(sess) > frozen, "turned on again, the millstone stayed still"
