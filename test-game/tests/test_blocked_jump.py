"""A jump that cannot land still leaves the character facing where they meant
to jump.

In RM2k the turn belongs to `Game_Character::Jump`, and it comes **before**
`MakeWay`: it sets the direction, and the `facing` if it is not locked, and
only afterwards asks whether the destination cell can be stepped on. If it
cannot, `SetJumping(false)` and it returns false, but the turn has already
happened. With the route without "skip if it cannot", `UpdateMoveRoute`
retries the jump frame by frame with the character already turned; the ROM
skips it —see `step_route` and `ev_route_frame`— and the only thing copied is
the turn.

Until 2026-09-30 the ROM turned only if the jump could land. No case covered
it: it came up reading the fence of map 12, where the hero already faces
where they jump when the jump fails.

The four cases are blocked against the edge of the map, which `can_fall`
rejects before anything else: that way they do not depend on what is painted
on map 6. Each route starts with a `face_*` towards a side other than the
jump's, so that "did not turn" and "turned" can be told apart.

They came from A Blurred Line's suite on 2026-11-29, where they ran on
its maps from test pages; here they are cases of the yard: see
`arrival.py`.
"""

from arrival import arrived



def run_the_route(sess, frames=90):
    """Runs the case's route and says whether anyone ended up in the air."""
    flew = False
    for _ in range(frames):
        sess.run(1)
        flew = flew or bool(sess.byte("route_jump")) or any(
            slot[13] for slot in occupied_slots(sess))
    return flew


def occupied_slots(sess):
    """The bytes of each occupied slot of `route_ev`."""
    base = sess._ram("route_ev")
    stride = sess.symbol("ROUTE_EV_STRIDE")
    raw = sess.console.ram(base, sess.symbol("ROUTE_EV_MAX") * stride)
    return [raw[k * stride:(k + 1) * stride]
            for k in range(sess.symbol("ROUTE_EV_MAX"))
            if raw[k * stride] != 0xFF]


def where_the_event_faces(sess):
    """The +8 of the only occupied slot: the yard has no page routes, so the only
    one is that of the case's `MoveEvent`."""
    slots = occupied_slots(sess)
    assert len(slots) == 1, (
        "only the slot of the case's route was expected and there are %d: the "
        "case stopped reproducing" % len(slots))
    return slots[0][8]


NAMES = {0: "up", 1: "right", 2: "down", 3: "left"}


def name(direction):
    return NAMES.get(direction, "$%02X" % direction)


def test_the_hero_turns_even_if_the_jump_cannot_land(core):
    """Facing up, jumps two to the left from x = 1: lands outside the map.

    RM2k leaves them facing left —and retries the jump, which the ROM
    skips—. Without the fix they kept facing up.
    """
    sess = arrived(core, "jump-blocked-hero")
    flew = run_the_route(sess)
    assert sess.word("tile_x") == 1, \
        "the hero did not stay at x = 1: the case stopped reproducing"
    assert not flew, "the hero jumped: the map's edge no longer stops them"
    assert sess.byte("hero_dir") == sess.symbol("DIR_LEFT"), (
        "the jump to the left could not land and the hero was left facing "
        "%s; RM2k turns before checking whether it can land"
        % name(sess.byte("hero_dir")))


def test_the_event_turns_even_if_the_jump_cannot_land(core):
    """The walker faces down and jumps ten up from y = 9: outside the map.

    It is the same `Game_Character::Jump`, with its own setup in the ROM
    (`build_ev_jump`). Without the fix it kept facing down.
    """
    sess = arrived(core, "jump-blocked-event")
    assert not run_the_route(sess), \
        "The walker jumped: the map's edge no longer stops them"
    faces = where_the_event_faces(sess)
    assert faces == sess.symbol("DIR_UP"), (
        "the jump up could not land and the walker was left facing %s; "
        "RM2k turns before checking whether it can land" % name(faces))


def test_the_locked_event_does_not_turn_with_a_jump_that_does_not_land(core):
    """The same with `lock_facing` first: `Jump` changes the direction, but
    the `facing` only if it is not locked, so it keeps facing down."""
    sess = arrived(core, "jump-blocked-event-locked")
    assert not run_the_route(sess), \
        "The walker jumped: the map's edge no longer stops them"
    faces = where_the_event_faces(sess)
    assert faces == sess.symbol("DIR_DOWN"), (
        "The walker has the direction locked facing down and a jump that did not "
        "land left them facing %s" % name(faces))


def test_the_locked_event_does_not_turn_with_a_landing_jump(core):
    """And with the jump that does land —passing through walls, so it lands
    for sure—: `Jump`'s turn does not override the `lock_facing` either.

    The ROM overrode it: the jump's turn did not look at the locked-direction
    bit, which the step does look at. It came out of writing the case above.
    """
    sess = arrived(core, "jump-event-locked")
    assert run_the_route(sess), \
        "The walker never jumped: the case stopped reproducing"
    faces = where_the_event_faces(sess)
    assert faces == sess.symbol("DIR_DOWN"), (
        "The walker has the direction locked facing down and the jump to the "
        "right left them facing %s" % name(faces))
