"""A page change keeps a route's place when the two routes have the same
codes, on the relay, map 146.

`Game_Event::RefreshPage` in easyrpg-player puts an event's own route back
on its first command when the active page changes, **unless** the old
page's route and the new one's have the same length and the same command
codes —`CompareMoveRouteCommandCodes`, the parameters not compared—; then
the event goes on where it was. Its comment says RPG_RT does it. The ROM
started every changed page's route over until 2026-12-15: see
`route_keep_note` in the runtime's `event_pages.s`, and the task
`a-page-change-restarts-a-route-with-the-same-commands`.

The relay's two walkers go round the same eight-step loop —down, three
right, up, three left—, repeating, at frequency 8, so they never stop
between steps. A bell, a parallel page, turns on switch 2021 half a second
after the map is entered, and each walker's second page comes on with
it, another graphic: the Keeper's with the same codes, the Starter's with
a `face_right` more at the end. The Keeper walks on as if nothing had
happened; the Starter starts over, with a step down, from wherever it
was —which is what shows that the bell rang halfway through the loop—.

Seen red with the tools of 26846bf1, before the change: the Keeper started
over too.
"""

from arrival import guided

RELAY = 146
# The events, in the order of their ids.
KEEPER, STARTER = 0, 1
BELL_SWITCH = 2021
# Each walker's loop, as the cells it steps onto from where it starts.
LOOP = ((0, 1), (1, 1), (2, 1), (3, 1), (3, 0), (2, 0), (1, 0), (0, 0))


def loop_from(start, steps):
    """The cells of the loop's first `steps` steps from `start`."""
    x, y = start
    return [(x + dx, y + dy) for dx, dy in (LOOP * (steps // len(LOOP) + 1))[:steps]]


def test_a_route_with_the_same_codes_goes_on(core):
    """The Keeper's walk is the same loop before the bell and after it,
    and the Starter's is not: it starts over on its second page."""
    sess = guided(core, "Relay", RELAY)
    assert not sess.switch(BELL_SWITCH), "the bell rang before the map was looked at"
    keeper, starter = sess.event(KEEPER), sess.event(STARTER)
    walked = []
    for _ in range(240):
        sess.advance()
        walked.append((sess.event(KEEPER), sess.event(STARTER), sess.switch(BELL_SWITCH)))
    assert walked[-1][2], "the bell did not ring"
    keeper_cells = [keeper]
    starter_cells = [starter]
    for k, s, _ in walked:
        if k != keeper_cells[-1]:
            keeper_cells.append(k)
        if s != starter_cells[-1]:
            starter_cells.append(s)
    steps = len(keeper_cells) - 1
    assert steps > len(LOOP), "the Keeper walked %d steps: too few to see the bell" % steps
    assert keeper_cells[1:] == loop_from(keeper, steps), (
        "the Keeper's walk is not the same loop after the bell: %s" % keeper_cells)
    assert starter_cells[1:] != loop_from(starter, len(starter_cells) - 1), (
        "the Starter did not start over: the bell rang at the start of the loop, "
        "and the test shows nothing: %s" % starter_cells)
