"""The cloister, map 56: the hero standing, and walking each way until a wall
stops them, past an event whose autostart page is empty; and arriving there
tinted, sent by an autostart that tints the screen and teleports.

They were A Blurred Line's `tests/rpgmaker/test_walk_golden.py`, in the
ports, until 2026-11-30: `test_hero` on its maps 11, 20, 21, 32, 6, 73, 119
and 348, which no playthrough reaches —it stays there on 1, 8, 17 and 18—,
and `test_event`, map 4's opening page, both from test pages.

* **Walking until a wall**, up, down, left and right, a new console each:
  the walk is held until the hero stops, and what stopped them has to be
  the wall, on the cell the room's size says. A walk that does not walk
  gives the same picture as the hero standing, and its golden would defend
  it: that is why the cells are counted.
* **The empty autostart page** is A Blurred Line's Rat Tracks B1 idiom, the
  one that left that map frozen forever: the Stillness's first page turns
  its switch on, and its second, on that switch, is autostart and empty,
  which is how RM2k disables an event. In RM2k it runs every frame and ends
  at once; the walks are what say it does not hold the map.
* **The stage manager of the wings**, map 58, with the cue on —the guide's
  "Wings, cued"—, turns it off, tints the screen blue in a second, waited,
  and sends the hero here: what is seen on arriving is the cloister
  already tinted, without a key touched. A Blurred Line opens with that
  page.
"""

import pytest

from rm2k_snes_harness import golden

from play import boot, go_to

CLOISTER = 56
LANDING = (9, 7)
# The Stillness's switch: its first page turned it on.
STILLED = 1916
# The room inside its walls: x 3 to 16, y 2 to 12.
WALLS = {"up": (9, 2), "down": (9, 12), "left": (3, 7), "right": (16, 7)}
# Ticks held, more than the longest walk —seven cells of eight ticks— and
# the stop against the wall.
HELD = 90


def in_the_cloister(core, label="Cloister"):
    sess = boot(core)
    go_to(sess, label)
    sess.until("control on the cloister",
               lambda: sess.map_() == CLOISTER and sess.has_control(), 600)
    return sess


def test_standing(core):
    sess = in_the_cloister(core)
    assert sess.cell() == LANDING
    sess.run(60)
    assert sess.switch(STILLED), "the Stillness's first page did not run"
    golden("cloister-none", sess.image(), core)


@pytest.mark.parametrize("direction", ("up", "down", "left", "right"))
def test_walking_to_the_wall(core, direction):
    sess = in_the_cloister(core)
    sess.run(HELD, holding=(direction,))
    assert sess.cell() == WALLS[direction], (
        "holding %s from %s the hero should stop against the wall at %s, and "
        "is at %s" % (direction, LANDING, WALLS[direction], sess.cell()))
    # And it is the wall that stops them: one more cell is closed.
    x, y = sess.cell()
    sess.run(16, holding=(direction,))
    assert sess.cell() == (x, y), "the hero went through the wall"
    assert not sess.byte("step_left")
    golden("cloister-%s" % direction, sess.image(), core)


def test_the_wings_tint_and_send_the_hero_here(core):
    sess = in_the_cloister(core, "Wings, cued")
    assert sess.cell() == LANDING
    # The tint takes a second, waited, before the Teleport; the arrival's
    # fade, then the screen settled.
    sess.run(60)
    golden("cloister-tinted", sess.image(), core)
