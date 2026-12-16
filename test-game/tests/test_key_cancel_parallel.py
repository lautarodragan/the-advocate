"""B caught by a parallel common event that answers with a message: the
message, and no pause menu.

It is LISA: The First's "Exit Game?" —a parallel common event that waits
for cancel with `KeyInputProc` and asks with a box— and Ib's picture menu.
In RPG_RT the parallels run before the hero (`Game_Map::Update`), the one
waiting takes the press and starts its message on that same frame, and
`Game_Player::Update` only asks for the menu with no message active
—easyrpg's `game_player.cpp`, "ESC-Menu calling"—. So the message wins and
the menu is never asked for. Until 2026-12-16 the console asked for it
anyway: the box was still being composed, `msg_open` was off, and the menu
opened first and the question came when it closed.

The case `key-cancel-parallel`, from the tester's "Hero and keys", lands on
the clearing and turns on switch 2077, whose parallel common event 171
waits for cancel into variable 88, shows a box and turns itself off.

The other half, that B with **nothing** waiting for it still opens the menu,
is `test_pause_menu.py`'s.
"""

from play import playing, screen_opened

from test_key import CLEARING, REACHED, VARIABLE, on_the_clearing

SWITCH = 2077


def test_cancel_taken_by_a_parallel_shows_its_box_and_no_menu(core):
    sess = playing(core, "key-cancel-parallel")
    on_the_clearing(sess)
    sess.run(REACHED)
    assert sess.switch(SWITCH), "the case did not turn the parallel on"
    assert sess.has_control(), "something is in the way of the hero"
    assert sess.variable(VARIABLE) == 0, "the parallel answered by itself"

    # One tick, and then hardware frames: with the menu open `ticks` does
    # not advance, and a second tick would never come.
    sess.advance("b")
    sess.console.hold()
    assert sess.variable(VARIABLE) == 6, (
        "the parallel did not take the B: the variable says %d"
        % sess.variable(VARIABLE))
    assert not screen_opened(sess), (
        "B opened the pause menu over the parallel's box")
    sess.until("the parallel's box", sess.box_up, 120)

    # And closing it does not bring a menu that was waiting behind it.
    sess.press("a")
    sess.until("the box closed", lambda: not sess.byte("msg_open"), 120)
    assert not screen_opened(sess), "the menu opened when the box closed"
    assert sess.map_() == CLEARING
    assert not sess.switch(SWITCH), "the parallel did not finish"
