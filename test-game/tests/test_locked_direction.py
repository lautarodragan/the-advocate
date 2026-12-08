"""What has its direction locked does not face where it walks.

RM2k has two things that lock the direction, and in easyrpg both end up in
the same `lock_facing`:

* commands 26 and 27 of a route —`SetFacingLocked`—, which hold the same for the
  hero as for an event and **stay set when the route ends**: only
  a 27 takes them off, or in an event the page change;
* the page's animation type —`IsDirectionFixedAnimationType`: 2, 3 and
  4—, which `SetAnimationType` copies to the lock.

`Game_Character::Move` changes the direction and calls `UpdateFacing`, which with the
lock does not touch `facing`, which is what is drawn. The hero's pad goes through
the same `Move`, so it does not turn either. A route's `face_*`, on the other hand,
write `facing` directly and do turn.

taro saw it on the SNES, on 2026-09-30, in the vehicles, which have CharSets
made not to turn: each row is another vehicle or the same one in another colour. The
race car (maps 49 to 54) is the hero with 13 and 26; Lashe
City's tram (map 9, EV27) and the agency's (map 28, EV11 and EV12) are events with
"fixed graphic" that a forced route moves.

They came from A Blurred Line's suite on 2026-11-29, where they ran on
its maps from test pages; here they are cases of the yard: see
`arrival.py`.

The vehicles are the yard's cart, a fixed graphic facing left, and the
locked hero talks to the talker above them.
"""

from arrival import arrived

# The cart, event 9 of the yard.
CART = 9



def event_slot(sess, event):
    """The bytes of the event's `route_ev` slot, by its RM2k number."""
    base = sess._ram("route_ev")
    stride = sess.symbol("ROUTE_EV_STRIDE")
    raw = sess.console.ram(base, sess.symbol("ROUTE_EV_MAX") * stride)
    slots = [raw[k * stride:(k + 1) * stride]
             for k in range(sess.symbol("ROUTE_EV_MAX"))
             if raw[k * stride] == event - 1]
    assert len(slots) == 1, \
        "event %d has no slot: the case stopped reproducing" % event
    return slots[0]


NAMES = {0: "up", 1: "right", 2: "down", 3: "left"}


def name(direction):
    return NAMES.get(direction, "$%02X" % direction)


def test_the_pad_does_not_turn_the_locked_hero(core):
    """The route sets it facing right and locks it; the pad, after the
    route, makes it walk up and down without turning it.

    It is the race car: without the fix, each arrow set the row of
    that direction, which in that CharSet is another car.
    """
    sess = arrived(core, "lock-hero")
    sess.run(30)
    assert sess.byte("hero_dir") == sess.symbol("DIR_RIGHT"), \
        "the route did not leave the hero facing right: the case stopped reproducing"
    for arrow in ("down", "up", "left"):
        sess.run(20, holding=(arrow,))
        sess.run(20)
        assert sess.byte("hero_dir") == sess.symbol("DIR_RIGHT"), (
            "with the direction locked facing right, the %s arrow "
            "left it facing %s" % (arrow, name(sess.byte("hero_dir"))))


def test_the_locked_hero_talks_where_it_tried_to_go(core):
    """Locked facing down, the up arrow against the yard's talker
    neither turns it nor moves it, but A talks to him: `CheckActionEvent` looks at the
    cell of `GetDirection`, which `Move` set to up, and not that of `facing`.

    It came from 109's lookout: at speed 3 its route is cut before the 27
    —in RM2k too, measured in the original— and Talan arrived locked at
    Emily's house. Without the fix A looked where it is drawn and could not
    talk to her. In the game it no longer happens: there Talan goes at 4 from Dr.
    Vago, see `test_tint_wait.py`; the ROM arrived at 3 because the
    `TintScreen` did not wait.
    """
    sess = arrived(core, "lock-hero-talks")
    sess.run(30)
    assert sess.byte("hero_dir") == sess.symbol("DIR_DOWN"), \
        "the route did not leave the hero facing down: the case stopped reproducing"
    y0 = sess.word("tile_y")
    sess.run(20, holding=("up",))
    sess.run(10)
    assert sess.word("tile_y") == y0, (
        "the hero went up: the talker no longer blocks the way and the case "
        "tests nothing")
    assert sess.byte("hero_dir") == sess.symbol("DIR_DOWN"), \
        "the arrow turned the locked hero"
    sess.press("a")
    for _ in range(60):
        if sess.byte("msg_open"):
            break
        sess.run(1)
    assert sess.byte("msg_open"), \
        "locked, A did not talk to the talker it tried to go up towards"


def test_the_pad_still_walks_with_the_direction_locked(core):
    """The lock is the drawing's and not the step's: the locked hero walks
    where the arrow points, which is `Move(dir)` with `SetDirection`."""
    sess = arrived(core, "lock-hero")
    sess.run(30)
    y0 = sess.word("tile_y")
    sess.run(20, holding=("up",))
    sess.run(20)
    assert sess.word("tile_y") < y0, \
        "the locked hero did not go up with the up arrow"


def test_the_route_does_not_turn_the_locked_hero_until_27(core):
    """13, 26, down, left, 27, up: the two locked steps leave it
    facing right, and the one after the 27 turns it up."""
    sess = arrived(core, "lock-hero-route")
    seen = []
    for _ in range(120):
        sess.run(1)
        if 2 <= sess.byte("route_i") <= 4:
            seen.append(sess.byte("hero_dir"))
    assert seen, "the route never went through the locked steps"
    turns = sorted({name(d) for d in seen} - {"right"})
    assert not turns, (
        "with the direction locked, the route's steps made it face "
        "%s" % ", ".join(turns))
    assert sess.byte("hero_dir") == sess.symbol("DIR_UP"), (
        "after the 27 the step up had to turn it and it was left "
        "facing %s" % name(sess.byte("hero_dir")))


def test_the_fixed_graphic_event_does_not_turn_with_a_forced_route(core):
    """The yard's cart has "fixed graphic", facing left, and the
    route takes it down two cells: it has to keep being drawn as its
    page sets it.

    `ROUTE_EV_NO_FACE` is that: "as the page says". Without the fix, the slot
    the forced route takes for it is born without the fixed-direction bit —only
    the page's own route brought it, and the cart has none— and the step set it
    facing down.
    """
    sess = arrived(core, "tram-fixed")
    sess.run(90)
    slot = event_slot(sess, CART)
    assert slot[7] == 0 and slot[5] >= slot[4], \
        "the cart's route did not end: the case stopped reproducing"
    assert slot[8] in (sess.symbol("ROUTE_EV_NO_FACE"),
                       sess.symbol("DIR_LEFT")), (
        "the cart has a fixed graphic facing left and the route left it "
        "facing %s" % name(slot[8]))


# The yard's head, event 11: no graphic on its first page, a fixed one on
# the page switch 2030 gives it.
HEAD = 11


def test_a_page_s_fixed_graphic_holds_under_a_route_already_running(core):
    """`fixed-after-a-route`: a forced route takes the head while its page
    draws nothing, switch 2030 gives it a page with "fixed graphic", and a
    second route walks it down four cells: it has to show its page's
    column all the way, as RM2k's `SetupFromPage` sets the animation type
    under a forced route too.

    It is Vampires Dawn's map 58, where the guard's head flies off so and
    walked its CharSet's columns, a fairy every other step
    (`tasks/vampires-dawn-a-flying-head-turns-into-a-fairy.md` in the tasks
    repository): the slot the first route took was born without
    `ROUTE_FIXED_GRAPHIC`, a page change on a slot a forced route holds
    left it alone, and the second route reuses the slot.
    """
    sess = arrived(core, "fixed-after-a-route")
    columns = set()
    walked = False
    for _ in range(120):
        sess.run(1)
        slot = event_slot(sess, HEAD)
        if not (sess.switch(2030) and slot[7]):
            continue
        walked = True
        columns.add(slot[10])
        assert slot[12] & sess.symbol("ROUTE_FIXED_GRAPHIC"), (
            "the head walks with a fixed graphic and its slot does not say so")
    assert walked, ("the head never walked on its second page: the case "
                    "stopped reproducing")
    assert columns == {1}, (
        "the head walked with a fixed graphic and showed columns %s, not "
        "only its page's, 1" % sorted(columns))
