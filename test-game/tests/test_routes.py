"""Forced routes on the yard: `MoveEvent` on the hero and on an event, and
what hangs from them.

They came from A Blurred Line's `tests/rpgmaker/test_routes_golden.py`, in
the ports, on 2026-11-29, where they ran on that game's map 6 from test
pages; here each is a case of the meadow's board, which goes to the yard,
whose director runs it: see `arrival.py`. The cells and the ticks are the
ones they had there, since the yard keeps map 6's places —the open middle
at (50, 50), the walker at (22, 9) three cells above where the hero lands
at (22, 12)—, and a tick is counted from the same arrival.

The yard is grass with a lattice of flowers that shifts three cells a row,
so that a scroll is seen on every golden, and it has no animated tile: map
6's water changed step at tick 47, and some ticks there were chosen around
it; here nothing moves but the characters.

**None of these cases presses the pad**: the one walking is the route, and
a held pad would be a second source of movement.

The name that opens each docstring is the case's, which is also its
golden's.
"""

import pytest

from rm2k_snes_harness import golden

from arrival import arrived, at, hero_speed

# The yard's ghost, event 2: its row in the map's event table.
GHOST = 1

# Forced route on the hero: the case —which carries the route, the page's
# frequency and where it starts— and the ticks.
ROUTES = (
    ("route", (18, 60, 120, 400)),
    ("jump", (10, 14, 20, 26, 60)),
    ("through", (20, 40, 60)),
    ("anim", (4, 10, 16, 28, 34, 44)),
    ("route-slow", (20, 44, 88, 100, 150, 400)),
    ("route-freq", (20, 30, 40, 52)),
    ("route-speed", (10, 20, 30, 44, 60, 80)),
    ("route-speed-slow", (5, 33, 64, 70, 90, 120, 200)),
)


@pytest.mark.parametrize("name,ticks", ROUTES,
                         ids=[case[0] for case in ROUTES])
def test_route(core, name, ticks):
    """`route`: a forced route on the hero, at several ticks.

    What each case exercises, which is what decided its route:

        route            the steps that fit, with waits in between
        jump             commands 24 and 25, the jump
        through          going through walls: the `if (self.GetThrough())` of
                         `CheckOrMakeWayEx`, with the row of bushes in front
        anim             stopping and releasing the animation: the cycle
                         freezes on the middle pose and the character keeps
                         walking
        route-slow       a frequency other than 8: it stays still between
                         one command and the next, `1 << (9 - f)` frames after
                         a step and `1 << (8 - f)` after a turn
        route-freq       commands 30 and 31, the frequency from the route
        route-speed      28 and 29, the speed, which **stays set** when the
                         route ends: RM2k restores the frequency and not the
                         speed
        route-speed-slow both things at once

    **Neither the route nor the ticks are arbitrary**: the ones compared have
    to fall where the walk cycle is **not** on the standing column, because
    there a counter error is not seen. That is why the routes go in short legs
    with waits in between and not in one go.
    """
    sess = arrived(core, name)
    x, y = sess.cell()
    for tick in ticks:
        at(sess, tick)
        golden("%s-%d" % (name, tick), sess.image(), core)
        if (name, tick) in DOWN_AT_TICK:
            down, speed = DOWN_AT_TICK[name, tick]
            assert (sess.cell(), hero_speed(sess)) == ((x, y + down), speed), (
                "%s at tick %d: the hero has to have gone down %d cells "
                "from %s and have speed %d, and is at %s with %d"
                % (name, tick, down, (x, y), speed, sess.cell(),
                   hero_speed(sess)))


# Where the hero is, and at what speed, at ticks of `route-speed` and
# `route-speed-slow` where they stand between two steps: the cells are the
# route's (5 and 4 down) and the speed the one it leaves. RM2k restores the
# frequency when a route ends and not the speed, so `route-speed` goes back
# to 4 with its 29 and `route-speed-slow` stays at 5. On map 6, a grid that
# repeats, these ticks looked the same as no route at all, and this was the
# only check of them; on the yard the flowers show it too.
DOWN_AT_TICK = {
    ("route-speed", 30): (5, 4), ("route-speed", 44): (5, 4),
    ("route-speed", 60): (5, 4), ("route-speed", 80): (5, 4),
    ("route-speed-slow", 64): (2, 2), ("route-speed-slow", 90): (4, 5),
    ("route-speed-slow", 120): (4, 5), ("route-speed-slow", 200): (4, 5),
}


def test_route_event(core):
    """`route-event`: an event **without a graphic** walking its route.

    It is what `MoveEvent` adds on another event. Since the event is not seen,
    the only comparable thing is **how long it takes**, and that is exactly
    what the `ProceedWithMovement` behind it waits for; what is looked at on
    screen is the page's tint, which arrives when the route has finished.

    The route tests the steps that fit, one that bumps against the short
    hedge and is skipped **without spending a frame**, a wait that does spend
    one, and a turn that is instantaneous.

    The tint lands on tick 198: 197 is before it and 199 after, and the
    tick between is skipped on purpose, since a tint can come out split —the
    ROM uploads CGRAM in the **next** vblank—. In A Blurred Line this test
    looked at 89 and 91, both of them with the event still halfway through
    its route and no tint: the route had grown slower since the ticks were
    chosen, and the two goldens no longer saw what they were for. Here the
    walk is also asked, cell by cell.
    """
    sess = arrived(core, "route-event")
    for tick, cell in ((60, (23, 15)), (130, (21, 13)), (160, (21, 14))):
        at(sess, tick)
        assert sess.event(GHOST) == cell, (
            "on tick %d the ghost should be at %s and is at %s: up six, left "
            "two and the hedge's skipped, then down"
            % (tick, cell, sess.event(GHOST)))
    for tick in (197, 199):
        at(sess, tick)
        golden("route-event-%d" % tick, sess.image(), core)
    assert sess.event(GHOST) == (22, 15)


# An event with a graphic walking: the case —which carries the hero's cell,
# the route and the page's frequency— and the ticks.
NPCS = (
    ("npc", (10, 27, 40, 60)),
    ("npc-slow", (20, 44, 88, 100, 200)),
    ("npc-faces", (5, 30)),
    ("npc-faces-side", (5, 30)),
    ("npc-freq", (20, 40, 60, 80)),
    ("jump-npc", (3, 6, 10, 14, 20, 40)),
    ("npc-diagonal", (10, 25, 40, 70)),
    ("npc-diagonal-turns", (20, 40)),
    ("npc-toward-hero", (5, 25, 44, 70)),
)


@pytest.mark.parametrize("name,ticks", NPCS,
                         ids=[case[0] for case in NPCS])
def test_npc(core, name, ticks):
    """`npc`: an event **with a graphic** walking on screen, the yard's
    walker.

    It is the other half of `MoveEvent`: in `route-event` the event is
    invisible and all that is seen of it is how long it takes; here the
    position halfway through a step, the cycle's pose and the drawing order
    when the walker comes down onto the hero are compared too.

    One per thing: a frequency other than 8 —`npc-slow`—, `face_hero`
    —`npc-faces` and `npc-faces-side`, which is `GetDirectionToCharacter`:
    the axis with more distance rules and on a tie the vertical one—, the
    diagonals —`npc-diagonal`, the keeper in the yard's pen, where one step
    goes by its other L and the last is blocked both ways; see
    `test_the_keeper_steps_diagonally`—, where a diagonal leaves it facing
    —`npc-diagonal-turns`, which is not towards the corner— and `move_towards_hero` —`npc-toward-hero`, which looks at
    the seam: that the direction is recomputed on each command and that
    turning happens before checking whether it can move—.
    """
    sess = arrived(core, name)
    for tick in ticks:
        at(sess, tick)
        golden("%s-%d" % (name, tick), sess.image(), core)


# The keeper, event 3: its row in the map's event table.
KEEPER = 2


def test_the_keeper_steps_diagonally(core):
    """`npc-diagonal`: up and right, down and left, up and left, down and
    left, from (73, 10) in the pen. RPG_RT tries a diagonal vertical first
    and horizontal second: the second step's vertical L starts on the bush
    at (74, 10), so it goes by the other; the last finds bushes on both
    L's, at (72, 10) and (71, 9), and is refused. In A Blurred Line it was
    the barkeep behind map 10's bar, chosen because map 6 is open on every
    side and there the rule was not exercised."""
    sess = arrived(core, "npc-diagonal")
    for tick, cell in ((10, (74, 9)), (25, (73, 10)), (40, (72, 9)), (70, (72, 9))):
        at(sess, tick)
        assert sess.event(KEEPER) == cell, (
            "on tick %d the keeper should be at %s and is at %s"
            % (tick, cell, sess.event(KEEPER)))


PLACES = (("place", (14, 15, 20, 60)),
          ("place-still", (10, 60)))


@pytest.mark.parametrize("name,ticks", PLACES,
                         ids=[case[0] for case in PLACES])
def test_place(core, name, ticks):
    """`place`: planting an event on a cell, `ChangeEventLocation`.

    It is `MoveTo`, and its twist is in what it does **not** do: it does not
    touch the route nor where it faces, and it cuts the step in progress
    —`SetRemainingStep(0)`—. The two cases are planting the walker halfway
    through its route, where it has to go on with the steps it had left from
    the new cell, and planting it without any route.

    The ticks are not the wait's: `OP_DELAY n` releases the page on frame
    n+2, and chosen by eye they fell before the cut.
    """
    sess = arrived(core, name)
    for tick in ticks:
        at(sess, tick)
        golden("%s-%d" % (name, tick), sess.image(), core)


def npc_table(sess):
    """The ROM's table of drawn events, a row each: (key, x, event)."""
    size = sess.word("npc_total")
    raw = sess.console.ram(sess.symbol("npc_buf"), size)
    return [(raw[i + 4] | raw[i + 5] << 8, raw[i] | raw[i + 1] << 8, raw[i + 8])
            for i in range(0, size, 16)]


def test_place_crowd(core):
    """`place-crowd`: six events planted in one frame, three times over.

    The page plants them without a route, so the ROM moves each one's row
    and leaves it waiting, and puts all of them in their place at once
    before drawing —`npc_settle`, in the tools—: the rows cross each other
    up and down the table, two land on the same row of cells, and the last
    round stacks them in a column where each one covers the one above and
    its neighbours, so a row out of its order draws wrong.

    Every tick it also reads the table: sorted as RM2k draws —greater key,
    then greater X, then greater id— and each event in it once. A row lost
    or written twice by the sort shows there before it shows in a golden.
    """
    sess = arrived(core, "place-crowd")
    for tick in range(1, 91):
        at(sess, tick)
        rows = npc_table(sess)
        assert rows == sorted(rows, reverse=True), \
            "tick %d: the table is out of order: %s" % (tick, rows)
        events = [row[2] for row in rows]
        assert len(set(events)) == len(events), \
            "tick %d: an event twice in the table: %s" % (tick, events)
        if tick in (10, 45, 80):
            golden("place-crowd-%d" % tick, sess.image(), core)


def test_stop_routes(core):
    """`stop-routes`: `HaltAllMovement`, every route abandoned at once.

    The walker and the hero walking four cells each; at 24 ticks the page
    cuts both, and only then does the `ProceedWithMovement` behind it
    release it and the tint is applied. It is sharp by construction: without
    the command both routes go on to the end and the tint arrives dozens of
    frames later. One of the ticks looks at them walking, another stopped
    with the tint on, and two are controls.

    Seen red in A Blurred Line with `op_stop_routes` changed to a bare
    `jmp other` —the command accepted and not done—: 59.89% on tick 34.
    """
    sess = arrived(core, "stop-routes")
    for tick in (20, 26, 34, 40):
        at(sess, tick)
        golden("stop-routes-%d" % tick, sess.image(), core)


def test_anchored(core):
    """`anchored`: the message window still with the map scrolling.

    The window is a tilemap of its own with HDMA and not cells stamped onto
    the map's tilemap, and this is what checks it: during a message the only
    thing that moves the camera is **a forced route**, which is exactly the
    RM2k case that forced that architecture —`UpdateMoveRoute` runs before
    the `IsMessageActive` guard—. The page is a route and a message, and the
    window stays open —nobody presses A— with the yard scrolling behind.

    **The ticks are chosen by the camera's remainder against 8**: stamping
    the window onto cells of the map's tilemap can only land right when
    `camera_x` and `camera_y` are multiples of 8.
    """
    sess = arrived(core, "anchored")
    for tick in (21, 23, 50, 130):
        at(sess, tick)
        golden("anchored-%d" % tick, sess.image(), core)


# Route command 34: the case, the graphic it changes to and the ticks.
GRAPHICS = (
    ("graphic", "People2 0", (10, 25, 40, 70)),
    ("invisible", "Nobody 0", (10, 25, 40, 70)),
    ("graphic-hero", "People2 0", (10, 20, 25, 40)),
    ("hero-invisible", "Nobody 0", (10, 25, 40)),
    ("graphic-hero-own", "People3 0", (10, 20, 25, 40)),
)


@pytest.mark.parametrize("name,graphic,ticks", GRAPHICS,
                         ids=[case[0] for case in GRAPHICS])
def test_graphic(core, name, graphic, ticks):
    """`graphic`: a character that changes graphic halfway through a route.

    It is command 34, the only `MoveCommand` with an **operand**. Two
    things that are not the same: that it changes —it keeps walking with
    another graphic, with the cycle's pose where it was— and that it
    disappears, which is what happens on changing to `Nobody`, a CharSet
    without a single opaque pixel.

    The first two are on the walker and the rest **on the hero**, which is
    the other path: its graphic comes from the actors' table, and the ROM
    moves its pointer to `hero_poses` because the actor's twelve poses are
    written with the same shape as an entry of `npc_poses`.

    `graphic-hero-own` is a CharSet that belongs to no leader and that no
    event takes: only the hero shows it, so it goes in the leaders' palette
    with its own colours —`hero_colors`—, which the ROM uploads when taking
    it. Without uploading them, the hero comes out with the leader's
    colours.

    The routes are on the yard's director and not on the board's page so
    that the converter sees them on the yard, and puts their graphics in its
    sprite bank: in A Blurred Line the test pages needed `--test-graphic`
    for that.
    """
    sess = arrived(core, name)
    for tick in ticks:
        at(sess, tick)
        golden("%s-%d" % (name, tick), sess.image(), core)


def test_sprite_actor(core):
    """`sprite-actor`: an **actor's** CharSet, changed on the fly.

    It is `ChangeSpriteAssociation`, and it is what A Blurred Line's car
    chase stands on, where the hero *is* the car. The page changes the
    leader's CharSet to `People2` **after the wait**, so the tick before
    looks at it with the database's graphic and the one after with the new
    one. What this does **not** look at: that the change survives a
    teleport.
    """
    sess = arrived(core, "sprite-actor")
    for tick in (10, 30):
        at(sess, tick)
        golden("sprite-actor-%d" % tick, sess.image(), core)


STEPPINGS = (("route-steps-on", (16, 24, 200)),
             ("route-passes", (100, 200)),
             ("route-steps-on-tail", (50, 200)))


@pytest.mark.parametrize("name,ticks", STEPPINGS,
                         ids=[case[0] for case in STEPPINGS])
def test_route_steps_on(core, name, ticks):
    """`route-steps-on`: a forced route that ends on the yard's mat, a touch
    event, and another that goes over it.

    The rule is that of `Game_Player::UpdateMovement`: on finishing a step
    the cell is checked **unless the hero has a forced route set**, and a
    move that is the route's last command cancels it entirely before that
    check. That is: the steps in the middle step on nothing, the last one
    does.

    A route that ends on the mat and opens its message, one that **passes**
    over it and opens nothing, and one that ends with the page still
    running —RM2k does not lose the touch: it leaves it waiting and runs it
    when the page ends—.
    """
    sess = arrived(core, name)
    for tick in ticks:
        at(sess, tick)
        golden("%s-%d" % (name, tick), sess.image(), core)
    assert sess.box_up() == (name != "route-passes"), (
        "%s: the mat's message is %s" % (name, "up" if sess.box_up() else "not up"))


# The case, which lands the hero, and which way the pad walks.
STEP_ON = (("step-on", "up"),
           ("through-chest", "left"),
           ("through-petals", "left"))


@pytest.mark.parametrize("name,direction", STEP_ON,
                         ids=[case[0] for case in STEP_ON])
def test_step_on(core, name, direction):
    """`step-on`: the hero walks with the pad and steps on the mat.

    The walk **stops** on stepping: while the interpreter has a page in the
    foreground the pad does not move, which is RM2k's
    `if (Game_Map::IsAnyEventStarting()) return;`. Without that the hero
    took one step too many while the message was being composed.

    The two `through` ones run a route first, with command 36 set and not a
    single step, to leave the hero in a state: what is looked at is that the
    flag it leaves does not keep applying to the walk with the pad.

        through-chest   the yard's chest, a CharSet on the hero's layer: it
                        has to stop the hero. In A Blurred Line it was a chest of
                        map 20, the defect taro reported: after taking the
                        Hover-Tram one could walk over the chests
        through-petals  the yard's petals, a tile below the hero: they must
                        **not** stop them, and they walk over it. It is the pair's
                        control: making every layer stop turns it red

    **It is the only one here that holds the pad**, and the 200 ticks are a
    fixed number and not a plan: what is looked at is where it stopped.
    """
    sess = arrived(core, name)
    x, y = sess.cell()
    at(sess, 200, holding=(direction,))
    golden(name, sess.image(), core)
    if name == "through-chest":
        assert sess.cell() == (61, 30), "the chest let the hero to %s" % (sess.cell(),)
    if name == "through-petals":
        assert sess.cell()[0] < 59, "the petals stopped the hero at %s" % (sess.cell(),)
