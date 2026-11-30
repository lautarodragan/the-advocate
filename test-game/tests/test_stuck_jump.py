"""A jump that is the last command of a forced route has to land.

In RM2k the jump is not brought down by the route processor: it is brought
down by `Game_Character::Update`, which looks at `IsJumping()` **before**
looking at whether there are commands left, and `Game_Character::UpdateMovement`
is the one that turns off `SetJumping(false)` when the countdown reaches zero.
A jump in the air is not "standing still" —`IsStopping()` is
`!(IsMoving() || IsJumping())`— so while it lasts neither the route nor the
pad is read, and `IsAnyMovePending` still takes it as pending:
`MoveRouteFinished` is turned on only inside `UpdateMovement`.

Our `move_hero` called `step_route` only while `route_i < route_n`, and
`step_route` was the only one that brought `route_jump` down. With the jump as
the last command the counter was already at the end on the next frame, so
nobody touched the countdown again: the hero stayed floating halfway through
the arc forever. taro saw it on map 11, when Talan jumps from the scare and
stays up there while talking, and captured it frame by frame on the console
—`/extras/capturas/ares/`—.

**It is not an edge case**: 196 of the game's 410 routes with a jump end in
the jump.

The events did not have it, and the reason is measured in
`test_an_event_route_ending_in_a_jump_does_not_hang`: for them `move_events`
calls `ev_route_frame` once per frame no matter what, without looking at the
command counter, which is exactly what the hero did not do.

They came from A Blurred Line's suite on 2026-11-29, where they ran on
its maps from test pages; here they are cases of the yard: see
`arrival.py`.
"""

from arrival import arrived



def no_route_nor_message(sess, frames):
    """Runs `frames` ticks closing every message that opens."""
    for _ in range(frames):
        if sess.byte("msg_open"):
            sess.press("a")
        else:
            sess.run(1)


def event_jumps(sess):
    """What the jump of each occupied event route slot has left.

    It is byte +13 of `route_ev`, the same one `any_routes` looks at to know
    that an event is still in the air.
    """
    base = sess._ram("route_ev")
    stride = sess.symbol("ROUTE_EV_STRIDE")
    raw = sess.console.ram(base, sess.symbol("ROUTE_EV_MAX") * stride)
    return [raw[k * stride + 13] for k in range(sess.symbol("ROUTE_EV_MAX"))
            if raw[k * stride] != 0xFF]


def test_the_hero_lands_when_the_jump_is_the_last_command(core):
    """The bare case: a forced route of one jump and nothing behind it.

    Without the fix `route_jump` stays at 232 —`JUMP_STEP` minus the first
    countdown— and `hero_y` at 323 with the destination cell already at
    `tile_y = 22`, indefinitely. The landing number is not written: at rest
    `jump_hero_position` leaves `hero_y = tile_y * 16`, because the countdown
    it subtracts is zero.
    """
    sess = arrived(core, "camera-jump-stuck")
    no_route_nor_message(sess, 120)
    assert sess.byte("route_jump") == 0, (
        "the jump was left with %d in the air: nobody brings it down when the "
        "route has already been consumed" % sess.byte("route_jump"))
    assert sess.word("hero_y") == sess.word("tile_y") * 16, (
        "the hero was left at hero_y = %d and their cell is tile_y = %d, which "
        "at rest is %d: they half landed"
        % (sess.word("hero_y"), sess.word("tile_y"),
           sess.word("tile_y") * 16))


def test_a_proceed_with_movement_waits_for_the_heros_jump(core):
    """A `ProceedWithMovement` right behind the jump does not let go of the
    page until the hero touches the ground.

    It is `IsAnyMovePending`, which for the player is
    `IsMoveRouteOverwritten() && !IsMoveRouteFinished()`, and
    `MoveRouteFinished` is turned on inside `UpdateMovement`, that is, when
    the jump ends. `any_routes` did not look at `route_jump`, so the page went
    on with the hero still in the air.
    """
    sess = arrived(core, "jump-final-wait")
    flying = 0
    for _ in range(120):
        if sess.byte("route_jump"):
            flying += 1
            assert sess.running_a_page(), (
                "the page let go of control with the hero %d from the ground: "
                "`any_routes` is not looking at the jump" % sess.byte("route_jump"))
        elif flying:
            break
        sess.run(1)
    assert flying, \
        "the jump was never in the air: the case stopped reproducing"
    assert sess.byte("route_jump") == 0, \
        "the jump did not end in 120 frames"
    no_route_nor_message(sess, 10)
    assert not sess.running_a_page(), \
        "the page did not end after the hero landed"


def test_a_teleport_to_the_same_map_does_not_leave_the_hero_arcing(core):
    """A `Teleport` fired with the hero in the air leaves them in their cell
    and with no pending arc.

    It is the only way the hero has of changing cell without going through
    the jump: the same-map teleport shortcut writes `hero_x`/`hero_y` from
    `entry_x`/`entry_y` and calls `fill_window`, but does **not** touch
    `route_jump`. If an arc were left, `jump_advance_hero` would move the hero
    again up to 29 px from where the teleport put them —dy for what was left,
    over 16— with the window freshly filled. In RM2k that does not happen
    because `MoveTo` does `SetRemainingStep(0)` and `GetSpriteY` stops
    subtracting the arc on the spot.

    Measured: here it does not happen either, and for a reason that is not
    RM2k's but one of timing. A `Teleport` costs the fade —the new cell shows
    up some ninety ticks after the command— and a hero's jump lasts eleven at
    speed 4, and thirty-two at speed 1. The jump always lands first. The test
    is here so that it is known if that ever stops holding, because the order
    is the only thing holding it up.
    """
    sess = arrived(core, "jump-teleport-in-air")
    flew = False
    there = False
    for _ in range(300):
        sess.run(1)
        flew = flew or bool(sess.byte("route_jump"))
        if sess.word("tile_x") == 30:         # the cell it teleports to
            there = True
            break
    assert flew, "the hero never jumped: the case stopped reproducing"
    assert there, \
        "the teleport to the same map never arrived: the case stopped reproducing"
    assert sess.byte("route_jump") == 0, (
        "the hero reached the destination with %d of arc still left: the next "
        "frames are going to move them from where the teleport put them"
        % sess.byte("route_jump"))
    assert sess.word("hero_y") == sess.word("tile_y") * 16, (
        "they arrived at tile_y = %d and their hero_y is %d, which at rest is %d"
        % (sess.word("tile_y"), sess.word("hero_y"),
           sess.word("tile_y") * 16))


def test_an_event_route_ending_in_a_jump_does_not_hang(core):
    """The same hole in the events, which do not have it.

    It is here and not in a comment because it is the only thing holding up
    that the hero's fix does not have to be repeated on the other side:
    `move_events` calls `ev_route_frame` for every occupied slot, without
    looking at whether it has commands left, so the jump's countdown goes down
    anyway. If someone someday gives it the guard `move_hero` had, this goes
    red.
    """
    sess = arrived(core, "jump-final-event")
    flying = 0
    for _ in range(180):
        if any(event_jumps(sess)):
            flying += 1
        elif flying:
            break
        sess.run(1)
    assert flying, \
        "no event got to jump: the case stopped reproducing"
    assert not any(event_jumps(sess)), (
        "an event was left in the air with %s: nobody brings its jump down"
        % event_jumps(sess))
    no_route_nor_message(sess, 10)
    assert not sess.running_a_page(), \
        "the page did not end after the event landed"
