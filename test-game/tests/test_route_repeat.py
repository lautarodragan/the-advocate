"""A forced route with "repeat" set walks lap after lap.

`MoveEvent`'s third parameter is the route's `repeat`. In RPG_RT
`Game_Character::UpdateMoveRoute` goes back to the first command when the
commands run out and `repeat` is set, once per frame at most, and sets
`move_route_finished` all the same; `ProceedWithMovement` waits only for
that —`Game_Map::IsAnyMovePending` asks `!IsMoveRouteFinished()`—, so the
page goes on after the first lap and the character keeps walking until
another route or a `HaltAllMovement` replaces it. Until 2026-12-15 the
console walked it once: see tasks/a-forced-routes-repeat-flag-is-dropped.md
in the-advocate-work.

The laps, map 133:

* Director, (10, 6): sends Pacer, at (4, 3), two cells right and two back,
  repeating; waits for all movement and sets variable 2187 to 1. The case
  `repeats` lands below Director, facing him.
* Walker, (14, 6): sends the hero a cell down and back, repeating; waits
  for all movement and sets variable 2188 to 1; waits three seconds; halts
  all movement, waits for it, and sets 2189 to 1. The case `repeats-hero`
  lands below Walker, facing him.
* Stopper, (18, 6): sends both, Pacer and the hero, round and round, and
  after three seconds gives each **a route without commands**; a second
  later, variable 3170 to 1. `ForceMoveRoute` replaces the route there was
  and, with nothing to walk, cancels. The case `repeats-empty` lands below
  Stopper, facing him. Until 2026-12-20 the compiler dropped such a route
  and nothing stopped: see
  tasks/an-empty-route-does-not-stop-the-one-that-walks.md.

Seen red with the tools before the change: Pacer walks one lap, and the
hero stands still through the three seconds. And with those before the
third's: both walk on after the empty route.
"""

from play import playing

LAPS = 133
PACER = 0
EVENT_DONE, HERO_LAPPED, HERO_HALTED = 2187, 2188, 2189
BOTH_STOPPED = 3170


def arrive(core, case, cell):
    sess = playing(core, case)
    sess.until("on the laps with control",
               lambda: sess.map_() == LAPS and sess.has_control(), 600)
    assert sess.cell() == cell, "the hero is at %s" % (sess.cell(),)
    return sess


def test_an_events_repeating_route_walks_lap_after_lap(core):
    sess = arrive(core, "repeats", (10, 7))
    sess.press("a")
    ends, last = 0, sess.event(PACER)
    for _ in range(900):
        sess.advance()
        now = sess.event(PACER)
        if now != last and now == (6, 3):
            ends += 1
        last = now
    assert ends >= 3, (
        "Pacer reached the far end of its route %d times in 900 ticks: the "
        "route did not repeat" % ends)
    assert sess.variable(EVENT_DONE) == 1, (
        "the page did not go on after the first lap: it waited for a route "
        "that never finishes")


def test_the_heros_repeating_route_walks_until_it_is_halted(core):
    sess = arrive(core, "repeats-hero", (14, 7))
    sess.press("a")
    sess.until("the first lap", lambda: sess.variable(HERO_LAPPED) == 1, 600)
    downs, last = 0, sess.cell()
    for _ in range(600):
        if sess.variable(HERO_HALTED):
            break
        sess.advance()
        now = sess.cell()
        if now != last and now == (14, 8):
            downs += 1
        last = now
    assert downs >= 2, (
        "the hero went down %d times after the first lap: the route did not "
        "repeat" % downs)
    sess.until("control after the halt", sess.has_control, 600)
    assert sess.variable(HERO_HALTED) == 1
    # Halted, the pad has the hero again.
    here = sess.cell()
    for _ in range(40):
        sess.advance("left")
    assert sess.cell() != here, "the hero does not walk after the halt"


def test_a_route_without_commands_stops_the_one_that_repeats(core):
    sess = arrive(core, "repeats-empty", (18, 7))
    sess.press("a")
    cells = set()
    for _ in range(900):
        if sess.variable(BOTH_STOPPED):
            break
        sess.advance()
        cells.add((sess.cell(), sess.event(PACER)))
    assert sess.variable(BOTH_STOPPED) == 1
    assert len({hero for hero, _ in cells}) == 2 and len({p for _, p in cells}) == 3, (
        "they did not walk before the empty route: %s" % sorted(cells))
    sess.until("control", sess.has_control, 600)
    stopped = sess.cell(), sess.event(PACER)
    for _ in range(300):
        sess.advance()
        assert (sess.cell(), sess.event(PACER)) == stopped, (
            "%s walked on after a route without commands"
            % ("the hero" if sess.cell() != stopped[0] else "Pacer"))
    # And the pad has the hero again.
    for _ in range(40):
        sess.advance("left")
    assert sess.cell() != stopped[0], "the hero does not walk after it"
