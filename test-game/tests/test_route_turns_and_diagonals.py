"""The move commands a route did not have until 2026-10-14: the hero's
diagonals (4 to 7), forward (11), the relative turns (16 to 20) on the hero
and on events, the random step on the hero (8), and on the hero the ones
that look at the hero (9, 10, 21, 22).

A Blurred Line uses none of them; Sunset over Imdahl, Vampires Dawn and The
Book of Three do, and the ports' `tests/test_route_moves.py` plays two of
The Book of Three's. These look at each command alone, on the yard —they
came from A Blurred Line's suite on 2026-11-29, where they ran on its map
6—. The walker —event 1, row 0 of the table, facing left on its page— is
at (22, 9), and the hero lands at (24, 11), in the open ground around it,
or at (20, 9), for what turns and does not walk. What is compared is what
easyrpg's `Game_Character::Move`, `UpdateFacing` and the `Turn*` do:

    hero-diagonal             faces right, up and right, faces up, up and
                              left, down and left, and up and left into
                              the walker, which neither L lets through
    hero-diagonal-second-leg  from under the walker, up and right: the vertical
                              L starts on him, so it goes by the other
    hero-forward              Sunset's step back —lock, 180, forward, 180,
                              unlock— and then forward facing up
    hero-turns                up, 90 right, 90 right, 90 left, 180
    hero-random-turns         twelve quarter turns at random and a random
                              facing
    hero-random-steps         sixteen random steps
    hero-faces-himself        22, 21, 10 and 9 on the hero, which look at
                              himself: up, down, a step up and one down
    npc-turns                 the walker: 90 right from his page's facing, left,
                              180, right, and forward
    npc-random-turns          the walker: twelve quarter turns at random
"""

from arrival import arrived

WALKER = 0          # the walker's row in the yard's event table
WALKER_EVENT = 1
# What the case's page sets last: a variable, since the ROM's switch table
# holds 2048 and the yard's numbers start past it.
FINAL = 2401
UP, RIGHT, DOWN, LEFT = 0, 1, 2, 3
FRAMES = 900


def walk(case, core, read):
    """Runs the case tick by tick until its last variable, and returns the
    sequence of what `read(sess)` gave, without repeating a value, from the
    arrival on the yard."""
    sess = arrived(core, case)
    seen = []
    for _ in range(FRAMES):
        sess.run(1)
        value = read(sess)
        if not seen or seen[-1] != value:
            seen.append(value)
        if sess.variable(FINAL):
            return sess, seen
    raise AssertionError("the page of %r did not reach the end: it did not "
                         "compile, or the route did not finish" % case)


def after(cells, start):
    """The cells from the start on, without it: the route may begin on the
    same tick the map arrives, before the first one is recorded."""
    return cells[1:] if cells and cells[0] == start else cells


def hero_pixels(sess):
    return sess.word("hero_x"), sess.word("hero_y")


def hero_facing(sess):
    return sess.byte("hero_dir")


def walker_facing(sess):
    """the walker's facing in his route slot, +8: $FF while the route has not
    turned him. See `route_ev` in `runtime/low_ram.s`."""
    base = sess._ram("route_ev")
    stride = sess.symbol("ROUTE_EV_STRIDE")
    raw = sess.console.ram(base, sess.symbol("ROUTE_EV_MAX") * stride)
    for k in range(sess.symbol("ROUTE_EV_MAX")):
        if raw[k * stride] == WALKER_EVENT - 1:
            return raw[k * stride + 8]
    return None


def test_the_hero_walks_diagonally_and_faces_as_rm2k(core):
    """Each diagonal step moves both axes on every frame —the camera and the
    stripes of the window follow two at a time—; the facing is the one he
    had if it is one of the step's two components and the opposite if not;
    and the step into the walker is refused by both L's, but turns him first."""
    sess, pixels = walk("hero-diagonal", core, hero_pixels)
    cells = [(x // 16, y // 16) for x, y in pixels if x % 16 == 0 and y % 16 == 0]
    assert after(cells, (24, 11)) == [(25, 10), (24, 9), (23, 10)], (
        "the hero should have stepped to (25, 10), (24, 9) and (23, 10) and "
        "stopped there, and went through %s" % cells)
    both = sum(1 for (x0, y0), (x1, y1) in zip(pixels, pixels[1:])
               if x0 != x1 and y0 != y1)
    assert both >= 3 * 7, (
        "a diagonal step moves both coordinates on every frame, and only %d "
        "frames did: %s" % (both, pixels))
    _, facings = walk("hero-diagonal", core, hero_facing)
    assert facings[-4:] == [RIGHT, UP, DOWN, UP], (
        "facing right he keeps it up and to the right; facing up, he keeps it "
        "up and to the left and turns down down and to the left; and facing "
        "down, up and to the left turns him up even if the walker stops the step. "
        "The facings were %s" % facings)


def test_the_hero_takes_the_other_l_when_the_first_is_blocked(core):
    sess, pixels = walk("hero-diagonal-second-leg", core, hero_pixels)
    assert sess.cell() == (23, 9), (
        "under the walker, up and to the right goes by the right and then up, "
        "and the hero is at %s" % (sess.cell(),))


def test_forward_steps_where_he_heads_and_keeps_the_facing(core):
    """Sunset over Imdahl's step back: locked facing right, 180 turns the
    facing too —`UpdateMoveRoute` sets it on turns, lock or not—, forward
    steps left, and 180 again faces right. Then, facing up, forward goes up."""
    sess, cells = walk("hero-forward", core, lambda s: s.cell())
    assert after(cells, (24, 11)) == [(23, 11), (23, 10)], (
        "a step back to the left and one up, and the hero went %s" % cells)
    assert sess.byte("hero_dir") == UP


def test_the_hero_turns_relative_to_his_facing(core):
    _, facings = walk("hero-turns", core, hero_facing)
    assert facings[-5:] == [UP, RIGHT, DOWN, RIGHT, LEFT], (
        "up, then 90 right, 90 right, 90 left and 180 should be up, right, "
        "down, right, left, and were %s" % facings)


def test_the_hero_turns_a_quarter_at_random(core):
    _, facings = walk("hero-random-turns", core, hero_facing)
    turns = facings[facings.index(UP):]
    quarters = [(b - a) % 4 for a, b in zip(turns, turns[1:])]
    assert len(quarters) >= 10 and all(q in (1, 3) for q in quarters[:-1]), (
        "twelve random quarter turns, each one a quarter one way or the "
        "other —the last is the random facing—: %s" % turns)
    assert {1, 3} <= set(quarters), "they all went the same way: %s" % turns


def test_the_hero_steps_at_random(core):
    sess, _ = walk("hero-random-steps", core, lambda s: s.cell())
    x, y = sess.cell()
    distance = abs(x - 24) + abs(y - 11)
    assert 0 < distance < 16, (
        "sixteen random steps should leave him off his cell and not in a "
        "line, and he is at %s" % ((x, y),))


def test_on_the_hero_the_hero_is_himself(core):
    """`GetDirectionToCharacter` on the same cell: down; away: up."""
    _, facings = walk("hero-faces-himself", core, hero_facing)
    assert facings[-5:] == [RIGHT, UP, DOWN, UP, DOWN], (
        "facing away from himself is up and toward him down, and stepping "
        "away and toward him turns him up and down: %s" % facings)
    sess, cells = walk("hero-faces-himself", core, lambda s: s.cell())
    assert after(cells, (24, 11)) == [(24, 10), (24, 11)], (
        "moving away from himself is a step up and toward him one down: %s"
        % cells)


def test_an_event_turns_relative_to_its_facing_and_goes_forward(core):
    """the walker's page faces left and the route has not turned him: 90 right
    starts from there —`face_diagonal`'s case—, so up."""
    sess, facings = walk("npc-turns", core, walker_facing)
    assert facings[-4:] == [UP, LEFT, RIGHT, DOWN], (
        "from left: 90 right is up, 90 left left, 180 right, 90 right down; "
        "the facings were %s" % facings)
    assert sess.event(WALKER) == (22, 10), (
        "forward facing down is a step down, and the walker is at %s"
        % (sess.event(WALKER),))


def test_an_event_turns_a_quarter_at_random(core):
    _, facings = walk("npc-random-turns", core, walker_facing)
    turns = facings[facings.index(UP):]
    quarters = [(b - a) % 4 for a, b in zip(turns, turns[1:])]
    assert len(quarters) >= 10 and all(q in (1, 3) for q in quarters[:-1]), (
        "twelve random quarter turns: %s" % turns)
    assert {1, 3} <= set(quarters), "they all went the same way: %s" % turns
