"""`TintScreen` with "wait" waits for as long as it lasts, even if the tint
arrives at once.

The parameters are (r, g, b, saturation, tenths, wait), and with the wait
`CommandTintScreen` does `SetupWait(tenths)`: the same wait as the Wait
command. The ROM does not do the gradient —the tint is set at once—, and
until 2026-10-05 it threw the wait away along with it: the page went on in
the same frame.

taro saw it in A Blurred Line, in Dalia's tank: the page gives the party the
tank, gives it a 58-step route and waits 8 seconds to turn back into Dalia,
and a speed the game gave back during a fade with wait was lost to the next
route. The cases, from the tester's "Commands", land on the workshop, map
24, and go on there:

* `tint-wait`: notes variable 2200, tints for a second with wait and gives
  the hero a route;
* `tint-wait-speed`: the hero one speed slower and then one faster, a
  half-second fade to black with wait, and a route that changes the hero's
  graphic, as Dr. Vago's page in A Blurred Line does.

They came from A Blurred Line's suite, in the ports, on 2026-11-30, where
they ran on its map 5.
"""

from workshop import arrived


def test_the_page_waits_for_the_tint(core):
    """A one-second tint with wait, and then a route: the route arrives at 60
    ticks from the tint, not on the same one."""
    sess = arrived(core, "tint-wait")
    sess.until("the tint", lambda: sess.variable(2200), 120)
    start = sess.tick
    sess.until("the route", lambda: sess.byte("route_n"), 120)
    arrives = sess.tick - start
    assert 55 <= arrives <= 62, (
        "the route after the tint arrived %d ticks after it, and the tint "
        "waits one second: 60" % arrives)


def test_the_route_runs_during_the_tint(core):
    """The faster speed's route runs during the fade, and the hero comes out
    at the speed they started with, 4: without the wait the graphic's route
    replaced it before it ran."""
    sess = arrived(core, "tint-wait-speed")
    sess.until("the page over", lambda: sess.switch(1401), 300)
    speed = sess.byte("FAR_HERO_SPEED")
    assert speed == 4, (
        "the hero was left at speed %d and not at 4: the graphic's route "
        "replaced the faster speed's before it ran" % speed)
