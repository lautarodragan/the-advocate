"""A jump with nothing between `begin_jump` and `end_jump` is a hop on the
spot, and it is drawn.

In RM2k `Game_Character::Jump` only asks `MakeWay` whether it can land when
the jump moves —`if (dx != 0 || dy != 0)`—: in place it jumps whatever the
cell is, and the arc is the usual one, `GetJumpHeight` over the same 256 of
`remaining_step`. The ROM asked `can_fall` always, and `can_fall` wants the
target passable from all four sides: a character standing on a cell that is
not —a passenger on the Hover-Tram's seats, a hero on a wall— had its hop
skipped without a trace.

taro saw it on 2026-11-18 in A Blurred Line's Hover-Tram, map 13: `EV0028`
sends `Jump1` and `Jump2` the route `[24, 25]` right before each "TRAM
PASSENGER" line, and nobody hopped. These came from that game's suite on
2026-11-29, and play on the yard: see `arrival.py`. Both stand on cells with no passage at
all. Every game but Desert Nightmare has routes like that, hundreds of
them: the sweep is in `tasks/a-jump-in-place-does-not-show.md`.
"""

from arrival import JUMP_PER_SPEED, arrived, ticks_in_the_air

# The yard's hopper, event 10, standing on a bush of the hedge's row: its row
# in the table.
HOPPER = 9


def slot_of(sess, event):
    """The bytes of the `route_ev` slot running a route on `event`, or None."""
    base = sess._ram("route_ev")
    stride = sess.symbol("ROUTE_EV_STRIDE")
    raw = sess.console.ram(base, sess.symbol("ROUTE_EV_MAX") * stride)
    for k in range(sess.symbol("ROUTE_EV_MAX")):
        if raw[k * stride] == event:
            return raw[k * stride:(k + 1) * stride]
    return None


def arc_of(sess, event):
    """How much the drawing of `event` is raised: byte +11 of its row in
    `npc_buf`, which `place_npc` subtracts from the object's Y."""
    stride = sess.symbol("NPC_STRIDE")
    for y in range(0, sess.word("npc_total"), stride):
        row = sess.console.ram(sess._ram("npc_buf") + y, stride)
        if row[8] == event:
            return row[11]
    raise AssertionError("event %d has no NPC row" % event)


def test_an_event_hops_in_place_on_a_cell_with_no_passage(core):
    """The hopper, on a bush, hops in place for as long and as high as in
    RM2k. Its page moves at speed 3, so `jump_speed` takes 16 per frame:
    fifteen ticks in the air, and the arc reaches 16 pixels when
    `remaining_step` is 128 —`GetJumpHeight`'s cap—. In A Blurred Line it
    was the Hover-Tram's two robbed passengers, played through the whole
    ride; without the fix the route consumed the pair on the first frame
    and the jump stayed at zero.
    """
    sess = arrived(core, "hop-in-place")
    for _ in range(60):
        if slot_of(sess, HOPPER) is not None:
            break
        sess.run(1)
    else:
        raise AssertionError("the hopper never got a route: the case stopped reproducing")
    start, in_the_air, highest, cells = sess.event(HOPPER), 0, 0, set()
    for _ in range(60):
        slot = slot_of(sess, HOPPER)
        cells.add(sess.event(HOPPER))
        if slot[13]:
            in_the_air += 1
            highest = max(highest, arc_of(sess, HOPPER))
        elif slot[5] >= slot[4]:
            break
        sess.run(1)
    expected = ticks_in_the_air(JUMP_PER_SPEED[3 - 1])
    assert in_the_air == expected, (
        "the hopper was %d ticks in the air with its route [24, 25]; in RM2k a "
        "hop in place at speed 3 lasts %d" % (in_the_air, expected))
    assert highest == 16, (
        "the hop was drawn at most %d pixels up; `GetJumpHeight` reaches 16"
        % highest)
    assert cells == {start}, (
        "the hopper moved from %s while hopping in place: %s"
        % (start, sorted(cells)))


def test_the_hero_hops_in_place_on_a_cell_with_no_passage(core):
    """The hero on the yard's hedge, facing left, hops in place.

    `ProceedWithMovement` holds the page while they are in the air, as it
    does for any jump: the hop is `IsJumping()`, and `MoveRouteFinished`
    turns on when it lands. The `facing` stays left —`Jump` only sets it
    when the jump moves— and the `direction` is down: `Jump` sets it before
    looking at the distance, with `dy >= 0`.
    """
    sess = arrived(core, "jump-in-place-hero")
    in_the_air = 0
    for _ in range(120):
        if sess.byte("route_jump"):
            in_the_air += 1
            assert sess.running_a_page(), (
                "the page let go of control with the hero %d from the ground"
                % sess.byte("route_jump"))
            assert (sess.word("tile_x"), sess.word("tile_y")) == (20, 13), \
                "the hero left their cell while hopping in place"
            assert sess.word("hero_x") == 20 * 16 and \
                sess.word("hero_y") == 13 * 16, \
                "the hero's pixels moved while hopping in place"
        elif in_the_air:
            break
        sess.run(1)
    expected = ticks_in_the_air(JUMP_PER_SPEED[4 - 1])
    assert in_the_air == expected, (
        "the hero was %d ticks in the air with [24, 25] on a wall cell; in "
        "RM2k a hop in place at speed 4 lasts %d" % (in_the_air, expected))
    assert sess.byte("hero_dir") == sess.symbol("DIR_LEFT"), \
        "the hop in place turned the hero: `Jump` keeps the facing in place"
    assert sess.byte("hero_heading") == sess.symbol("DIR_DOWN"), \
        "`Jump` sets the direction down in place, with `dy >= 0`"
    for _ in range(10):
        sess.run(1)
    assert not sess.running_a_page(), \
        "the page did not end after the hero landed"
