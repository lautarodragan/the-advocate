"""What a page's own route carries after a command: the graphic of a 34.

In RM2k a page that moves by a custom route runs every command of it, as a
`MoveEvent` does (`Game_Character::UpdateMoveRoute`). Until 2026-12-24 the
compiler had no way to give an own route the graphic of a 34 and left the
route out whole: the event stood still. Now it goes as in a forced one, with
its index in the map's table behind it.

The quick-change, map 860, in the order of its events:

* *Quick-change* repeats a route that gives it another graphic, none, and its
  own back, half a second or more of each.
* *Unseen* has a page that draws nothing; its route dresses it and takes a
  step down, so what comes after the operand is walked too.
* The three *looks* stand still with each graphic, and are what the other two
  are compared with, pixel by pixel.
"""

from arrival import guided
from test_stepping_by_the_page import drawing

QUICK_CHANGE_ROOM = 860
QUICK, UNSEEN, FIRST, SECOND, DRESSED = range(5)
# Where the two that change are, and a cell of bare ground.
QUICK_AT, UNSEEN_AT, BARE = (5, 6), (8, 6), (10, 6)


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
    order = ["second", "none", "first"]
    start = order.index(laps[0][0]) if laps[0][0] in order else 0
    expected = [order[(start + k) % 3] for k in range(len(laps))]
    assert [what for what, _ in laps] == expected and len(laps) >= 4, laps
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
