"""A parallel's teleport, battle, shop, inn, save, name screen, menu or
`EraseScreen` waits for the box another parallel has up.

RM2k's commands that leave the map, open a scene or erase it all start with `if
(Game_Message::IsMessageActive()) return false;`: the command is tried again on
the next frame, until no box is open. The foreground never gets there with one
open; a parallel does. Until 2026-12-19 the console ran it at once, and the map
changed, or a screen opened, under a box nobody had answered.

The reception, map 611. The Doorkeeper, a parallel page, shows a box, "One at a
time."; the Clerk, another, waits half a second and asks for what each case says
—its page, by variable 3120—, and then writes 1 in 3122. The menu is the camp's
journal, whose subject is Wren. In `leaves-it` there is
no Doorkeeper: the Clerk teleports and shows a box of his own in the same frame.

Seen in RPG_RT, under Wine, for the teleport, the recall, the battle, the shop,
the free inn, the save and the `EraseScreen`. The paid inn is the odd one: there RPG_RT writes its
question over the other's box, and the console waits.
"""

import pytest

from battle import in_battle, play_frames
from play import playing

RECEPTION, CLEARING = 611, 4
CLOSED, ASKED = 3121, 3122
# The Clerk's half second and as long again and more.
WELL_PAST = 120


def left(sess):
    """Whether something took the screen from the map: another map, a battle,
    a screen of the menu's or a fade."""
    return (sess.map_() != RECEPTION or in_battle(sess)
            or bool(sess.byte("menu_open")) or bool(sess.byte("fade")))


def with_the_box_up(core, case):
    sess = playing(core, "under-a-box-" + case)
    sess.until("the Doorkeeper's box",
               lambda: sess.map_() == RECEPTION and sess.box_up(), 600)
    return sess


def opens(sess, what, frames=300):
    """Frames until `what` is so: a screen's loop does not run the map's
    clock."""
    for _ in range(frames):
        if what():
            return
        sess.console.run(1)
    raise AssertionError("the box closed and it did not open")


@pytest.mark.parametrize("case, opened", [
    ("teleport", lambda s: s.map_() == CLEARING),
    ("recall", lambda s: s.map_() == CLEARING),
    ("battle", in_battle),
    ("shop", lambda s: s.byte("menu_open")),
    ("inn", lambda s: s.byte("fade")),
    ("inn-paid", lambda s: s.byte("pick_active")),
    ("save", lambda s: s.byte("menu_open")),
    ("name", lambda s: s.byte("menu_open")),
    ("menu", lambda s: s.byte("menu_open")),
    ("erase", lambda s: s.byte("fade")),
])
def test_it_waits_for_the_box(core, case, opened):
    sess = with_the_box_up(core, case)
    for _ in range(WELL_PAST):
        sess.console.run(1)
        assert sess.box_up() and not left(sess), (
            "it did not wait for the Doorkeeper's box")
        assert not sess.byte("GOLD_ON"), "the gold window is over his box"
    assert not sess.variable(CLOSED) and not sess.variable(ASKED)
    play_frames(sess, "a", 2)    # a screen opened by it runs no tick
    opens(sess, lambda: opened(sess))
    assert sess.variable(CLOSED) == 1, "the Doorkeeper's page did not go on"


def test_a_parallels_box_closes_when_the_map_changes(core):
    """RM2k's `Game_Interpreter_Map::OnMapChange` closes a parallel's box."""
    sess = playing(core, "under-a-box-leaves-it")
    sess.until("on the clearing", lambda: sess.map_() == CLEARING
               and not sess.byte("fade"), 600)
    for _ in range(60):
        assert not sess.byte("msg_open") and not sess.byte("msg_state"), (
            "the old map's box is up over the new one")
        sess.run(1)
    assert sess.has_control()
