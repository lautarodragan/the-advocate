"""The pause menu's Status and Order, RPG Maker 2003's, in a 2000 game that
asks for them: `runtime/status_screen.s` and `order_screen.s`, the task
`a-2003-game-s-menu-leaves-out-status-row-order-and-wait`.

The `status-and-order` cartridge, whose `--menu-status` and `--menu-order`
are what `[menu] status` and `[menu] order` give a whole game. `status-one`
leaves the Hero alone on the clearing with a name of twelve wide letters, the
longest the editor takes, no face, no title and nothing on; `status-four` makes a party of four in the
arena:

* Bartholomew, dead, at the last level, with nothing on;
* Wren, poisoned, with a quarter of her HP or less and no SP, with a knife,
  a vest and a straw hat, and neither shield nor accessory;
* Kael and Mira, who join in the arena, whole and without a face.

What it does not cover: the class, which only a 2003 game's actor has —the
ports' Zounds—; and that `release`'s menu, which asks for neither, is the
one it was, which every golden of `test_pause_menu.py` says.
"""

import pytest

from rm2k_snes_harness import Session, golden

from battle import ARENA, LANDING, talk, until_mode, until_the_battle
from play import TITLE_HEADROOM, cursor_to, menu_row, open_the_pause_menu, tap
from screens import compare, distinct_pixels, press, settle, transition, whole

CARTRIDGE = "status-and-order"
WREN, BARTHOLOMEW, KAEL, MIRA = 11, 12, 7, 8
JOINED = [BARTHOLOMEW, WREN, KAEL, MIRA]
RUNNER = 22


def playing(core, case):
    sess = Session(core, case=case, on=CARTRIDGE)
    if case == "status-four":
        sess.until("the arena", lambda: sess.map_() == ARENA, 900)
        sess.until("the party", lambda: party(sess) == JOINED, 300)
    sess.until("control", sess.has_control, 600)
    return sess


def party(sess):
    return list(sess.console.ram(sess._ram("party"), sess.word("party_n")))


def enter(sess, command):
    """The pause menu, and A on `command`."""
    open_the_pause_menu(sess)
    cursor_to(sess, menu_row(sess, command), "pause menu")
    press(sess, "a", TITLE_HEADROOM)


def status(sess, member=0):
    enter(sess, "MENU_STATUS")
    for _ in range(member):
        press(sess, "down")
    press(sess, "a", TITLE_HEADROOM)
    settle(sess)


# --- the menu ----------------------------------------------------------------


def test_the_menu_has_the_two_after_equip(core):
    sess = playing(core, "status-four")
    open_the_pause_menu(sess)
    rows = [menu_row(sess, m) for m in ("MENU_EQUIPMENT", "MENU_STATUS",
                                        "MENU_ORDER", "MENU_SAVE", "MENU_END")]
    assert rows == [2, 3, 4, 5, 6]
    golden("status-menu", sess.image(), core)


def test_order_is_grey_for_one_alone(core):
    """`Scene_Menu` disables it with one member, and A does nothing."""
    sess = playing(core, "status-one")
    enter(sess, "MENU_ORDER")
    golden("status-menu-alone", sess.image(), core)
    assert sess.byte("title_sel") == menu_row(sess, "MENU_ORDER")


# --- Status ------------------------------------------------------------------


def test_the_status_of_each_of_four(core):
    """From the first, to the right until it comes round, and to the left
    once: each settled screen is its golden."""
    sess = playing(core, "status-four")
    status(sess)
    names = ["status-bartholomew", "status-wren", "status-kael", "status-mira"]
    compare(sess, names[0], core, "a dead one at the last level")
    for name in names[1:] + names[:1]:
        press(sess, "right")
        compare(sess, name, core, "to the right")
    press(sess, "left")
    compare(sess, names[-1], core, "to the left, from the first")


def test_the_status_of_whom_the_menu_chose(core):
    """The bar on the second member: the same screen going there from the
    first one shows. B goes back to the menu, on Status, and B closes it,
    with the map as it was."""
    sess = playing(core, "status-four")
    sess.console.run(1)
    before = sess.image()
    status(sess, member=1)
    compare(sess, "status-wren", core)
    press(sess, "b", TITLE_HEADROOM)
    assert sess.byte("menu_open")
    assert sess.byte("title_sel") == menu_row(sess, "MENU_STATUS")
    press(sess, "b", TITLE_HEADROOM)
    assert not sess.byte("menu_open")
    assert not distinct_pixels(before, sess.image()), "the map came back changed"


def test_the_status_of_one_alone(core):
    """No face, no title, the longest name; left and right have nowhere to
    go."""
    sess = playing(core, "status-one")
    status(sess)
    compare(sess, "status-alone", core)
    for side in ("left", "right"):
        press(sess, side, 20)
        compare(sess, "status-alone", core, side)


@pytest.mark.parametrize("side", ("right", "left"))
def test_the_face_changes_with_its_text(core, side):
    """Frame by frame, from Wren —with a face, and a condition in its
    colour— to one without, and back: the screen before and then the one
    after, and nothing in between."""
    sess = playing(core, "status-four")
    status(sess, member=1)
    seen = transition(sess, side)
    assert whole(seen), "going %s: %s" % (side, seen)
    back = "left" if side == "right" else "right"
    seen = transition(sess, back, after="status-wren", core=core)
    assert whole(seen), "and back: %s" % (seen,)


# --- Order -------------------------------------------------------------------


def take(sess, member):
    """The cursor to `member`, and A."""
    cursor_to(sess, member, "order screen", at="CM_SUBJ")
    press(sess, "a")
    settle(sess)


def test_order_canceled_halfway_changes_nothing(core):
    """Two taken; one that is taken already does nothing; B gives them back
    one at a time, and with none left goes back to the menu."""
    sess = playing(core, "status-four")
    enter(sess, "MENU_ORDER")
    compare(sess, "order-start", core)
    take(sess, 2)
    take(sess, 0)
    compare(sess, "order-two", core)
    press(sess, "a")
    compare(sess, "order-two", core, "A on one already taken")
    press(sess, "b")
    settle(sess)
    assert sess.byte("CM_TAB") == 1
    press(sess, "b")
    compare(sess, "order-start", core, "with everyone given back")
    press(sess, "b", TITLE_HEADROOM)
    assert sess.byte("title_sel") == menu_row(sess, "MENU_ORDER")
    assert party(sess) == JOINED
    golden("status-menu-on-order", sess.image(), core)


def ordered(sess):
    """Mira, Wren, Bartholomew and Kael, up to the question."""
    for member in (3, 1, 0, 2):
        take(sess, member)


@pytest.mark.parametrize("button", ("redo", "b"))
def test_redo_and_b_start_the_order_over(core, button):
    sess = playing(core, "status-four")
    enter(sess, "MENU_ORDER")
    ordered(sess)
    compare(sess, "order-question", core)
    if button == "redo":
        press(sess, "down")
        compare(sess, "order-question-redo", core)
        press(sess, "a")
    else:
        press(sess, "b")
    compare(sess, "order-start", core, button)
    assert party(sess) == JOINED


def test_the_question_comes_with_its_text(core):
    """The last one taken: the question's window and its answers show in the
    same frame."""
    sess = playing(core, "status-four")
    enter(sess, "MENU_ORDER")
    for member in (3, 1, 0):
        take(sess, member)
    cursor_to(sess, 2, "order screen", at="CM_SUBJ")
    settle(sess)
    seen = transition(sess, "a", after="order-question", core=core)
    assert whole(seen), "%s" % (seen,)


def test_the_new_order_reaches_the_menu_the_map_and_the_battle(core):
    sess = playing(core, "status-four")
    enter(sess, "MENU_ORDER")
    ordered(sess)
    press(sess, "a", TITLE_HEADROOM)
    want = [MIRA, WREN, BARTHOLOMEW, KAEL]
    assert party(sess) == want
    golden("order-menu", sess.image(), core)
    press(sess, "b", TITLE_HEADROOM)
    sess.until("control", sess.has_control, 600)
    assert sess.cell() == LANDING
    golden("order-map", sess.image(), core)
    talk(sess, RUNNER)
    until_the_battle(sess)
    until_mode(sess, "COMMAND")
    golden("order-battle", sess.image(), core)
