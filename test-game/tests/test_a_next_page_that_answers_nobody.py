"""Who talks to the hero goes on facing him if its next page answers nobody.

RM2k turns back who got another page while its own runs only if that page faces
another way or fixes the direction: `Game_Event::RefreshPage`. Until 2026-12-19
the console also turned back who got one that the hero could not have turned, with
no commands.

The gatehouse, map 630: four around the hero, who turn to him when talked to. Half
a second into each one's page a switch brings the next, which draws the same and
has neither trigger nor commands.

* *Sentry*, on the left, who stands still, and *Porter*, below, whom another
  event's page can send on a route, face the hero until theirs ends, and then face
  their own way again.
* *Dancer*, above, who steps in place, too.
* *Statue*, on the right, whom that route can also move, gets one that fixes the
  direction: he turns back as it comes.

Seen in RPG_RT, under Wine, as it is here.
"""

import pytest

from arrival import guided
from test_a_page_that_fixes_the_facing import (
    DOWN, LEFT, RIGHT, SETTLE, UP, facing, press_at)

GATEHOUSE = 630
SENTRY, PORTER, STATUE, DANCER = range(4)


@pytest.mark.parametrize("who, side, told, own, to_him, after", [
    (SENTRY, "left", 2900, UP, RIGHT, RIGHT),
    (PORTER, "down", 2901, DOWN, UP, UP),
    (STATUE, "right", 2902, UP, LEFT, UP),
    (DANCER, "up", 2903, LEFT, DOWN, DOWN),
], ids=["still", "walks", "fixed", "steps"])
def test_a_next_page_that_answers_nobody(core, who, side, told, own, to_him, after):
    sess = guided(core, "Gatehouse", GATEHOUSE)
    sess.until_control()
    assert facing(sess, who) == own
    press_at(sess, side)
    sess.run(SETTLE)
    assert facing(sess, who) == to_him
    sess.until("the new page", lambda: sess.switch(told), 60)
    sess.run(SETTLE)
    looked = 0
    while sess.running_a_page():
        assert facing(sess, who) == after
        sess.run(1)
        looked += 1
    assert looked > 30
    sess.until_control()
    sess.run(SETTLE)
    assert facing(sess, who) == own
