"""The event's touch from another layer, on the aviary, map 149.

RM2k fires a page whose trigger is the event's touch —`Trigger_collision`—
on a layer other than the hero's in two more ways than the hero stepping
onto it: `Game_Event::CheckEventCollision`, an event that stands still on
the hero's cell, and the `CheckEventTriggerHere({collision})` of
`Game_Player::UpdateNextMovementAction`, the hero standing on one, on every
frame he has control. So the event that reaches a still hero fires, and one
he stands on fires again each time its page ends. Zounds' Kuak-Man, map
178, is the first: its birds fly above and chase the hero. Until
2026-12-15 the ROM fired neither: the task
`the-event-s-touch-from-another-layer` in the-advocate-work.

The hero arrives on (5, 8), on the rug, below him, whose page counts in
variable 2214 and turns switch 2028 on at its third turn, which leaves it
a page with nothing. The bird, above, flies three cells left from (8, 8)
onto him: its page counts in 2213 and turns 2027 on, the same. Seen red
with the tools before the change: both at zero.
"""

from arrival import guided

AVIARY = 149
BIRD, RUG = 2213, 2214


def test_the_bird_that_reaches_him_and_the_rug_he_stands_on(core):
    sess = guided(core, "Aviary", AVIARY)
    sess.run(240)
    assert sess.variable(RUG) == 3, "the rug under the hero fired %d times" % sess.variable(RUG)
    assert sess.variable(BIRD) == 1, "the bird fired %d times" % sess.variable(BIRD)
