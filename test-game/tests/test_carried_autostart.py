"""An autostart page that asks for an actor's level runs, also when a page
carried from another map is what turns its switch on.

taro saw Vampires Dawn's morning scene lost on 2026-12-13: two pages
—map 88's balcony, choosing to sleep, and map 91's wolves, a touch page—
teleport to Valnar's room, map 87, and turn switch 127 on there; event 27
of map 87, an autostart on 127, never ran, and Valnar walked free while
Asgar and Alaine, drawn on the same switch, stood there. See
tasks/vampires-dawn-the-morning-scene-in-valnar-s-room-does-not-start.md
in the-advocate-work.

It was not the carried page: event 27's page asks `ConditionalBranch`
whether Valnar is at level 30 or more —RM2k's actor question 2,
`actor->GetLevel() >= p[3]`—, which the events compiler did not know, so
the whole page compiled to nothing and its record said no autostart. Now
it is `OP_IF_ACTOR` with `COND_ACTOR_LEVEL`: the level in the actor's
`FAR_EXP` slot.

The case `carried-autostart`, from the tester's "Commands", has the shape
Vampires Dawn has: it teleports to the bedchamber, map 90, waits five
frames there and turns switch 1993 on. The bedchamber's Waker (event 1)
has an autostart page on 1993 that counts its runs in variable 2050, asks
whether Bram, at his starting level 7, is at 7 or more (adds 1, or 10 in
its `else`) and at 8 or more (100, or 1000 in its `else`) into variable
2051, and shows a box; its Guest (event 2) is drawn on the same switch, as
Vampires Dawn's Asgar and Alaine.

What it does not cover: an actor with no experience slot —one no party
can have—, whose level is its database's starting level, which the
compiler carries in the operand's high byte. Every actor of the test game
has a slot.
"""

from rm2k_snes_harness import golden

from arrival import arrived

BEDCHAMBER = 90

# The Waker's switch, the variable that counts its runs and the one its
# two level branches add to.
MORNING = 1993
RUNS, LEVELS = 2050, 2051


def test_the_autostart_runs_when_the_carried_page_ends(core):
    sess = arrived(core, "carried-autostart", BEDCHAMBER)
    sess.until("the carried page turns the switch on",
               lambda: sess.switch(MORNING), 120)
    sess.until("the Waker's box", lambda: sess.byte("msg_open")
               and not sess.byte("msg_state"), 240, seen=True)
    assert sess.variable(RUNS) == 1, (
        "the Waker ran %d times" % sess.variable(RUNS))
    assert sess.variable(LEVELS) == 1001, (
        "Bram at level 7: %d, and 1001 is at 7 or more and not at 8"
        % sess.variable(LEVELS))
    golden("carried-autostart", sess.image(), core)
