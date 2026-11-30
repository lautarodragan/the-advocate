"""A page's conditions: a variable, and an item the party carries.

The workshop's chest, map 24, event 3, has two pages and none without a
condition: the first asks for variable 2203 at 8 or more and draws the
chest closed, the second asks for the Key, item 21, and draws it open. So
with 2203 at 7 there is no chest, at 8 it is closed, and with the Key it
is open: the page with the highest number whose conditions hold wins, as
`Game_Event::RefreshPage` does.

The cases `chest`, `chest-no` and `chest-key`, from the tester's
"Commands", put the hero on the workshop facing the chest, set 2203 and,
the last one, hand the Key. It came from A Blurred Line's suite, in the
ports, on 2026-11-29, where it was the Theatre Ruins' key chest of its map
133 and the same three cases.
"""

import pytest

from rm2k_snes_harness import golden

from play import playing

WORKSHOP = 24


@pytest.mark.parametrize("case", ("chest", "chest-no", "chest-key"))
def test_the_chest_by_its_page_conditions(core, case):
    sess = playing(core, case)
    sess.until("on the workshop with control",
               lambda: sess.map_() == WORKSHOP and sess.has_control(), 600)
    sess.run(10)
    golden(case, sess.image(), core)
