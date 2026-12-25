"""What a page's own route does besides moving: it changes its event's graphic,
plays a sound and fades it out.

In RM2k a page that moves by a custom route runs every command of it, as a
`MoveEvent` does (`Game_Character::UpdateMoveRoute`). Until 2026-12-24 the
compiler had no way to give an own route the graphic of a 34 and left the
route out whole: the event stood still. Now it goes as in a forced one, with
its index in the map's table behind it. The sound of a 35 and the
transparency of a 40 and a 41 did not leave the route out: they were dropped
from it, until that day too.

The quick-change, map 860, in the order of its events:

* *Quick-change* repeats a route that gives it another graphic, none, and its
  own back, half a second or more of each.
* *Unseen* has a page that draws nothing; its route dresses it and takes a
  step down, so what comes after the operand is walked too.
* *Knocker* plays `Knock` and waits, over and over.
* *Fader* goes five steps of transparency down and five up, so it is drawn or
  not: see `test_route_transparency.py`.
* The three *looks* stand still with each graphic, and are what the other two
  are compared with, pixel by pixel.

And the flowerbed, map 861: eighteen flowers that change graphic on their cell,
over and over, each at one of three paces —in step, so many would be held
still: `route::out_of_step`—, where the console walks twelve routes at once. The
first fourteen are out of sight of the hero, and hold the slots when the map loads.
A route like that can start over, so its slot is lent: the four in sight get
theirs, and a `MoveEvent` finds one.
"""

from rm2k_snes_harness import AUDIT, require

from arrival import guided
from test_sound_in_route import row, starts
from test_stepping_by_the_page import drawing

QUICK_CHANGE_ROOM = 860
QUICK, UNSEEN, FIRST, SECOND, DRESSED = range(5)
# Where the two that change are, and a cell of bare ground.
QUICK_AT, UNSEEN_AT, BARE = (5, 6), (8, 6), (10, 6)
FADER_AT = (8, 10)
FLOWERBED = 861
IN_SIGHT = [(30, 4), (32, 4), (34, 4), (36, 4)]
GARDENER, GARDENER_AT = 18, (31, 8)


def arrive(core):
    return guided(core, "Quick-change", QUICK_CHANGE_ROOM, seen=True)


def cell(sess, image, x, y):
    """The 24x32 pixels a character on that cell is drawn in, as `drawing`."""
    x = 16 * x - sess.word("screen_x") - 4
    y = 16 * y - sess.word("camera_y") - 16
    return image.crop((x, y, x + 24, y + 32)).tobytes()


def runs(seen):
    """`seen` without its repeats in a row, and how long each one lasted."""
    out = []
    for what in seen:
        if out and out[-1][0] == what:
            out[-1][1] += 1
        else:
            out.append([what, 1])
    return out


def test_an_own_route_changes_the_graphic_hides_it_and_gives_it_back(core):
    sess = arrive(core)
    image = sess.image().convert("RGB")
    names = {drawing(sess, image, FIRST): "first",
             drawing(sess, image, SECOND): "second",
             cell(sess, image, *BARE): "none"}
    assert len(names) == 3, "the looks do not tell apart"
    seen = []
    for _ in range(420):
        sess.run(1)
        image = sess.image().convert("RGB")
        seen.append(names.get(cell(sess, image, *QUICK_AT), "something else"))
    laps = runs(seen)[1:-1]
    assert len(laps) >= 4, "it hardly changes: %s" % laps
    order = ["second", "none", "first"]
    start = order.index(laps[0][0]) if laps[0][0] in order else 0
    expected = [order[(start + k) % 3] for k in range(len(laps))]
    assert [what for what, _ in laps] == expected, laps
    assert len({ticks for _, ticks in laps}) == 1, (
        "a change of graphic costs no frame, so every look lasts the same: %s" % laps)


def test_an_own_route_dresses_who_its_page_does_not_draw(core):
    sess = arrive(core)
    sess.run(120)
    assert sess.event(UNSEEN) == (UNSEEN_AT[0], UNSEEN_AT[1] + 1), (
        "the step after the change of graphic was not walked")
    image = sess.image().convert("RGB")
    assert (cell(sess, image, UNSEEN_AT[0], UNSEEN_AT[1] + 1)
            == drawing(sess, image, DRESSED)), "it is not drawn as its route says"


def test_an_own_route_plays_its_sound(core):
    sess = arrive(core)
    seen = starts(sess, 600)
    assert len(seen) >= 3, "the route's Knock played %d times" % len(seen)
    expected = row(sess)
    assert {sample for _, sample, _, _ in seen} == {expected[0]}
    ticks = [tick for tick, _, _, _ in seen]
    assert len({b - a for a, b in zip(ticks, ticks[1:])}) == 1, (
        "one a lap, and the laps last the same: %s" % ticks)


def test_an_own_route_fades_its_event_out_and_in(core):
    sess = arrive(core)
    image = sess.image().convert("RGB")
    names = {drawing(sess, image, FIRST): "seen", cell(sess, image, *BARE): "gone"}
    seen = []
    for _ in range(300):
        sess.run(1)
        image = sess.image().convert("RGB")
        seen.append(names.get(cell(sess, image, *FADER_AT), "something else"))
    laps = [what for what, _ in runs(seen)]
    assert len(laps) >= 4 and set(laps) == {"seen", "gone"}, laps


def test_the_flowers_in_sight_open_and_close(core):
    """Without lending, the twelve slots are the first twelve flowers' for the
    whole visit, and the ones on the screen stand still.

    And each one is seen in its two looks and in no other: when many change on
    one frame a pose waits its turn to go up, and its colours wait with it.
    Until 2026-12-25 they did not, and a flower was for a frame in the drawing
    of before with the new one's colours."""
    sess = guided(core, "Flowerbed", FLOWERBED, seen=True)
    sess.run(60)
    looks = {at: set() for at in IN_SIGHT}
    for _ in range(420):
        sess.run(1)
        image = sess.image().convert("RGB")
        for at in IN_SIGHT:
            looks[at].add(cell(sess, image, *at))
    still = [at for at, seen in looks.items() if len(seen) < 2]
    assert not still, "%s stand still" % still
    both = {at: len(seen) for at, seen in looks.items() if len(seen) > 2}
    assert not both, "looks that are neither of a flower's two: %s" % both


def test_the_flowers_change_inside_the_vblank():
    """The colours a flower keeps go to OAM at the end of the vblanks that had
    no room for its pose, which are the fullest: none lands on the screen."""
    require(AUDIT)
    sess = guided(AUDIT, "Flowerbed", FLOWERBED)
    sess.console.watch_the_display()
    kept = 0
    for _ in range(240):
        kept += bool(sess.byte("OLD_BACK_N"))
        sess.console.run(1)
    assert kept, "no flower waited for its pose"
    seen = sess.console.display_accesses
    assert not seen, "with the screen drawing: %s" % list(seen)[:5]


def test_a_forced_route_takes_a_flower_s_slot(core):
    """The bell sends the gardener two cells down."""
    sess = guided(core, "Flowerbed", FLOWERBED)
    sess.run(60)
    assert sess.event(GARDENER) == GARDENER_AT
    # Once: the page is over on its frame, and each A would send the gardener.
    sess.walk_until_blocked("up")
    sess.press("a")
    sess.run(60)
    x, y = GARDENER_AT
    assert sess.event(GARDENER) == (x, y + 2), "the MoveEvent was lost"
