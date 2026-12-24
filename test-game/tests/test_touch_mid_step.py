"""The event's touch while the hero is in a step, on the minefield, map 850.

RM2k's hero is on the new cell from the first frame of his step, and
`Game_Event::CheckEventCollision` asks nothing about the step: an event that
stands there, of the event's touch and on another layer, fires on the frame
after it starts. Until 2026-12-23 the ROM looked only once it ended, and an
event that had walked off by then did not fire: LISA's spiders, map 35, let
the hero through in half the crossings. The task
`event-touch-does-not-fire-while-the-hero-is-in-a-step` in the-advocate-work.

**Measured in RPG_RT 2000** under Wine, on 2026-12-23, with these same pages
on a bare map, a parallel page that writes the hero's pixel down on every
frame and the arrow held:

* the page first runs with the hero 4 pixels into the step, and again on
  every frame while he is there: the arrow does not take him off the cell
  until the page turns itself off;
* the step ends under a page that waits, that shows a message or that sends
  him on a route, which starts after it; and a teleport cuts it;
* one that sends its own event away runs once;
* one with no command at all does not run, nor hold him —a comment is enough
  for it to—;
* the other way round, an event that steps onto him while he stands fires on
  the frame after its step starts too;
* a page of the hero's touch, on the same cell, waits for the step to end.

The aisle is column 3, where the guide leaves the hero, and each lane is a
row to its right with its event on column 6. At its foot, the reel lets a
kite go that flies a cell onto him, slowly.
"""

import pytest

from arrival import guided

MINEFIELD = 850
AISLE, EVENT = 3, 6
MAT, SKATER, PLATE, HUSK, HATCH = 2, 3, 4, 5, 6
PLAQUE, SLIDE, SPIDER = 8, 10, 12
REEL = 13
KITE_ROW, SKATER_ROW = 7, 8     # in the ROM's table
PLATES, BITES, MATS, KITES, PUSHES = 2700, 2701, 2702, 2703, 2704
# The plate turns itself off here.
PLATE_LAST = 40


def on_lane(core, row, wait=0):
    """The hero in the aisle, at the head of lane `row`, standing."""
    sess = guided(core, "Minefield", MINEFIELD)
    for _ in range(200):
        if tile(sess) == (AISLE, row):
            break
        sess.advance("down")
    sess.run(16 + wait)
    assert sess.cell() == (AISLE, row)
    return sess


def tile(sess):
    """His cell as RM2k counts it, the new one from the step's first frame:
    the harness's `cell` is his pixels'."""
    return sess.word("tile_x"), sess.word("tile_y")


def onto_the_event(sess, row):
    """Right, up to the tick on which his cell is the event's."""
    for _ in range(60):
        sess.advance("right")
        if tile(sess) == (EVENT, row):
            assert sess.word("hero_x") == 16 * EVENT - 14
            return
    raise AssertionError("he never got to the event: %s" % (tile(sess),))


def test_the_page_runs_on_every_frame_he_is_there_from_the_step_s_second(core):
    sess = on_lane(core, PLATE)
    onto_the_event(sess, PLATE)
    assert sess.variable(PLATES) == 0, "it fired before RPG_RT does"
    seen = []
    for _ in range(PLATE_LAST):
        sess.advance("right")
        seen.append((sess.variable(PLATES), sess.word("hero_x")))
    start = 16 * (EVENT - 1)
    assert seen == [(n, start + min(2 + 2 * n, 16))
                    for n in range(1, PLATE_LAST + 1)]
    for _ in range(4):
        sess.advance("right")
    assert tile(sess) == (EVENT + 1, PLATE), "he is not let go"


def test_the_hero_s_touch_waits_for_the_step_to_end(core):
    sess = on_lane(core, MAT)
    onto_the_event(sess, MAT)
    for _ in range(8):
        if not sess.byte("step_left"):
            break
        assert sess.variable(MATS) == 0, "%d of the step left" % sess.byte("step_left")
        sess.advance("right")
    assert sess.variable(MATS) == 1


def test_a_teleport_cuts_the_step(core):
    sess = on_lane(core, HATCH)
    onto_the_event(sess, HATCH)
    sess.advance("right")
    assert sess.byte("fade") and sess.word("hero_x") == 16 * EVENT - 12
    sess.until("the fade over", lambda: not sess.byte("fade"), 600)
    assert (sess.word("hero_x"), sess.word("hero_y")) == (16 * 12, 16 * HATCH)
    sess.run(20)
    assert (sess.word("hero_x"), sess.word("hero_y")) == (16 * 12, 16 * HATCH)


def test_the_step_ends_under_a_message(core):
    sess = on_lane(core, PLAQUE)
    onto_the_event(sess, PLAQUE)
    sess.advance("right")
    assert sess.running_a_page()
    for _ in range(6):
        sess.advance("right")
    assert sess.word("hero_x") == 16 * EVENT and not sess.byte("step_left")
    sess.until("the box", sess.box_up, 200)
    sess.run(30, ("right",))
    assert sess.cell() == (EVENT, PLAQUE), "he walked under the message"
    sess.advance("a")
    sess.until("control", sess.has_control, 60)
    sess.run(60)
    assert sess.has_control(), "the plaque was read again"


def test_a_page_that_sends_its_own_event_away_runs_once(core):
    sess = on_lane(core, SKATER)
    onto_the_event(sess, SKATER)
    sess.advance("right")
    assert sess.variable(PUSHES) == 1 and sess.word("hero_x") == 16 * EVENT - 12
    sess.advance("right")
    assert sess.event(SKATER_ROW) == (EVENT + 1, SKATER), "it is not off yet"
    sess.run(8, ("right",))
    assert sess.word("hero_x") == 16 * EVENT, "the page does not hold him"
    sess.run(20, ("right",))
    assert tile(sess)[0] > EVENT and sess.variable(PUSHES) == 1


def test_a_page_with_no_command_lets_him_by(core):
    """The Frozen World's beaten monsters."""
    sess = on_lane(core, HUSK)
    onto_the_event(sess, HUSK)
    sess.run(8, ("right",))
    assert tile(sess) == (EVENT + 1, HUSK)


def test_a_route_starts_once_the_step_ends(core):
    sess = on_lane(core, SLIDE)
    onto_the_event(sess, SLIDE)
    path = []
    for _ in range(20):
        sess.advance()
        path.append((sess.word("hero_x"), sess.word("hero_y")))
    x, y = 16 * EVENT, 16 * SLIDE
    assert path == ([(x - 12 + 2 * n, y) for n in range(6)]
                    + [(x, y + 2 * n) for n in range(9)] + [(x, y + 16)] * 5)


@pytest.mark.parametrize("phase", range(12))
def test_nobody_gets_past_the_spider(core, phase):
    """It goes down and up a cell every six ticks, and a step takes eight:
    whenever he crosses, it stands on his cell in one of them."""
    sess = on_lane(core, SPIDER, wait=phase)
    onto_the_event(sess, SPIDER)
    for _ in range(9):
        sess.advance("right")
        if sess.variable(BITES):
            return
    raise AssertionError("he got past, onto %s" % (tile(sess),))


def test_the_kite_fires_while_it_comes_onto_him(core):
    sess = on_lane(core, REEL - 1)
    for _ in range(10):
        if tile(sess) != (AISLE, REEL):
            sess.advance("down")
    sess.until("the step over", lambda: not sess.byte("step_left"), 20)
    sess.until("the kite over him", lambda: sess.event(KITE_ROW) == (AISLE, REEL), 60)
    assert sess.variable(KITES) == 0, "it fired before RPG_RT does"
    sess.advance()
    assert sess.variable(KITES) == 1
