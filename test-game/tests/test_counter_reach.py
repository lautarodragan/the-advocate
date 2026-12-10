"""The action key across a counter: the keeper behind the bar answers.

RPG_RT, when nothing in front answers the action key and the upper tile in
front is a counter —the 0x40 of the ChipSet's upper passages, the
editor's Counter button—, asks the next cell the same way, and so on, up
to three cells past the one in front, only for action pages on the hero's
layer: `Game_Player::CheckActionEvent` and `Game_Map::IsCounter` in
easyrpg-player. `IsCounter` reads the tile through the map's
substitutions. Until 2026-12-09 the console asked only the cell in front,
and at Vampires Dawn's inn in Klennar Valnar could not talk to Aysha behind
the bar: see `try_action` in `runtime/action_key.s` and
tasks/talking-across-a-counter-reaches-nobody.md in the-advocate-work.

The counters, map 77, from the case `counter`, which lands the hero on
(3, 9) facing up. Each keeper turns a switch on when talked to:

* (3, 7), behind one counter tile: 1870.
* (6, 5), behind three: 1871.
* (9, 4), behind four, which is one too many: 1872 stays off.
* (12, 7), behind a plank drawn above the hero that is a counter: 1873.
* (14, 7), behind the same plank that is not one: 1874 stays off.
* (7, 12), behind two counter tiles to the hero's right: 1875.

And the director's two substitutions, made on arrival by the cases
`counter-away` and `counter-in`: the counter plank for the one that is
not, which leaves 1873's keeper out of reach, and the other way, which
brings 1874's in. The console swaps blocks, and the bit rides in the
block's passability, so the new block carries the new tile's.

A counter drawn below the hero cannot be swapped on the console —its upper
tile is baked into the background, and `TileSubstitution` of one does not
compile—, which is why the swapped one is a plank drawn above.

Seen red with the tools before the change: none of the keepers answers.
"""

from play import playing

ONE, THREE, FOUR, ABOVE, PLAIN, SIDE = 1870, 1871, 1872, 1873, 1874, 1875
COUNTERS = 77


def arrive(core, case="counter"):
    sess = playing(core, case)
    sess.until("on the counters with control",
               lambda: sess.map_() == COUNTERS and sess.has_control(), 600)
    assert sess.cell() == (3, 9), "the hero is at %s" % (sess.cell(),)
    return sess


def walk(sess, direction, cells):
    """`cells` steps `direction`, each until the hero stands still."""
    for _ in range(cells):
        before = sess.cell()
        for _ in range(60):
            sess.advance(direction)
            if sess.cell() != before:
                break
        else:
            raise AssertionError("the hero did not step %s from %s"
                                 % (direction, before))
        settle(sess, 0)


def settle(sess, ticks=30):
    for _ in range(60):
        if not sess.byte("step_left"):
            break
        sess.advance()
    for _ in range(ticks):
        sess.advance()


def face(sess, direction):
    """Toward what blocks `direction`, without moving: the bar."""
    here = sess.cell()
    for _ in range(4):
        sess.advance(direction)
    settle(sess, 4)
    assert sess.cell() == here, "the bar let the hero through to %s" % (
        sess.cell(),)


def talk(sess):
    sess.press("a")
    settle(sess)
    sess.until("control after the keeper", sess.has_control, 600)


def test_one_counter_tile(core):
    sess = arrive(core)
    talk(sess)
    assert sess.switch(ONE), (
        "the keeper behind one counter tile did not answer: the button "
        "asked only the counter")


def test_three_counter_tiles(core):
    sess = arrive(core)
    walk(sess, "right", 3)
    face(sess, "up")
    talk(sess)
    assert sess.switch(THREE), (
        "the keeper behind three counter tiles did not answer")


def test_four_counter_tiles_are_too_many(core):
    sess = arrive(core)
    walk(sess, "right", 6)
    face(sess, "up")
    talk(sess)
    assert not sess.switch(FOUR), (
        "the keeper behind four counter tiles answered: RPG_RT stops at "
        "three")


def test_across_to_the_side(core):
    sess = arrive(core)
    walk(sess, "down", 3)
    walk(sess, "right", 1)
    face(sess, "right")
    talk(sess)
    assert sess.switch(SIDE), (
        "the keeper behind two counter tiles to the right did not answer")


def test_the_plank_that_is_a_counter_and_the_one_that_is_not(core):
    sess = arrive(core)
    walk(sess, "right", 9)
    face(sess, "up")
    talk(sess)
    assert sess.switch(ABOVE), (
        "the keeper behind the counter plank, drawn above the hero, did not "
        "answer")
    walk(sess, "right", 2)
    face(sess, "up")
    talk(sess)
    assert not sess.switch(PLAIN), (
        "the keeper behind the plank that is no counter answered")


def test_a_counter_swapped_away_reaches_nobody(core):
    sess = arrive(core, "counter-away")
    walk(sess, "right", 9)
    face(sess, "up")
    talk(sess)
    assert not sess.switch(ABOVE), (
        "the plank swapped for one that is no counter still reaches across: "
        "the block kept the old tile's bit")


def test_a_counter_swapped_in_reaches(core):
    sess = arrive(core, "counter-in")
    walk(sess, "right", 11)
    face(sess, "up")
    talk(sess)
    assert sess.switch(PLAIN), (
        "the plank swapped for the counter one does not reach across: the "
        "block did not take the new tile's bit")
