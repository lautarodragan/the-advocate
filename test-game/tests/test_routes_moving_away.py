"""`MoveEvent` with the random step (8), moving away from the hero (10) and facing the other way (22).

All three are for events only, like `move_towards_hero` and `face_hero`. The
hero is at (20, 9) and the yard's walker —event 1, row 0 of the table— at
(22, 9), to their right, in open ground. They came from A Blurred Line's
suite on 2026-11-29, where they ran on its map 6:

    npc-far-of-hero   [10, 10, 10]: three steps to the right
    npc-to-random     sixteen steps with the 8
    npc-of-back       faces up and then with its back to the hero

`GetDirectionAwayCharacter` is `GetDirectionToCharacter` turned around in
every case, the tie included; here the x axis is the one that rules, so the
answer is right. The tie is covered only by the compiler's test: there is no
case with the hero on an exact diagonal.
"""

from arrival import arrived

WALKER = 0          # the walker's row in the yard's event table
# What the case's page sets last, and what `npc-of-back` sets when the
# walker ends up facing right: variables, since the ROM's switch table
# holds 2048 and the yard's numbers start past it.
FINAL = 2401
BACK = 2402
RIGHT = 1
FRAMES = 900


def until_the_end(case, core):
    sess = arrived(core, case)
    for _ in range(FRAMES):
        sess.run(1)
        if sess.variable(FINAL):
            return sess
    raise AssertionError("the page of %r did not reach the end: it did not "
                         "compile, or the route did not finish" % case)


def test_away_from_hero_walks_along_the_leading_axis(core):
    sess = until_the_end("npc-far-of-hero", core)
    assert sess.event(WALKER) == (25, 9), \
        "The walker should have taken three steps to the right, and is at %s" \
        % (sess.event(WALKER),)


def test_the_random_step_walks_and_not_in_a_straight_line(core):
    """Sixteen steps: it moved, and not always the same way. An 8 that always
    gave the same direction would end up sixteen cells away in a line."""
    sess = until_the_end("npc-to-random", core)
    x, y = sess.event(WALKER)
    distance = abs(x - 22) + abs(y - 9)
    assert distance < 16, "sixteen random steps all went the same way"
    assert distance > 0, "sixteen random steps left it where it was"


def test_looking_the_other_way_leaves_it_with_its_back_turned(core):
    """`face_away_from_hero`: the hero is to the left, it faces right."""
    sess = until_the_end("npc-of-back", core)
    assert sess.variable(BACK), \
        "the walker was not left facing right, with its back to the hero"
