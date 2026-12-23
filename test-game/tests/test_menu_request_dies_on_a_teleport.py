"""The B a parallel page takes to go to another map opens no menu there.

`Game_Player::Update` asks for the menu on that B —no page of the
foreground runs and no message is up—, and the hero serves it when his
route is over. But the `Teleport` of the same page comes first, and
`Game_Player::MoveTo` drops the request with it: easyrpg's
`SetMenuCalling(false)`. Until 2026-12-23 the ROM dropped it only on a jump
inside the same map, so the request crossed the fade and the pause menu
opened on the map arrived at. LISA: The First's inventory is a map one
leaves with B, and each time it was closed RPG Maker's menu, which that game
never shows, came up behind it.

The case `bag-closes`, from the tester's "Hero and keys", lands on the
ledge, map 810, with switch 3130 on: common event 850 waits for cancel into
variable 2670, turns the hero with a route —which is what holds the menu
back— and leaves for the clearing. That B with nothing waiting for it still
opens the menu is `test_pause_menu.py`'s.
"""

from play import playing, screen_opened

from test_key import CLEARING

LEDGE = 810
SWITCH = 3130
BAG_KEY = 2670


def test_the_menu_does_not_open_on_the_map_the_b_led_to(core):
    sess = playing(core, "bag-closes")
    sess.until("the bag open", lambda: sess.map_() == LEDGE
               and sess.switch(SWITCH) and sess.has_control(), 600)
    sess.run(20)
    sess.advance("b")
    sess.until("the clearing", lambda: sess.map_() == CLEARING, 300)
    assert sess.variable(BAG_KEY) == 6, "the parallel did not take the B"
    # Hardware frames and not ticks: with the menu up `ticks` stops.
    assert not screen_opened(sess, 600), (
        "the pause menu opened after the teleport the B asked for")
