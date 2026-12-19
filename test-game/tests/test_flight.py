"""More walkers by a movement type than the console walks at once: the ones
in sight are the ones that walk.

The flight, map 72, from the guide: the fair's grass, ten wanderers that
walk at random far east —the first ten events— and three that flee from
the hero at frequency 8 by the west end, where he lands. A walker by a
type takes a route slot only while four of the twelve stay free
—`walk_may_take`—, so the eight walkers' slots go to the first eight in
the map's order when it loads: the wanderers, out of sight. Until
2026-12-07 the three in sight stood at their cell for the whole visit, as
Vampires Dawn's villagers on Shannar Hinrichtung (57) stood when Asgar is
found out —eighteen vampires and four animals far from the square had the
slots—. Now a walker in sight with no slot takes one from a walker out of
sight, `walk_rotate` in `walk_by_type.s`, and gives it back when it is the
one out of sight.

Looked at by where each event is, in both cores: not drawn, so no golden
—the walks are the walkers' own draws, which a golden would pin to a
frame—.
"""

import pytest

from arrival import at, event_cell, guided

FLIGHT = 72
WANDERERS = range(10)
FLEEING = (10, 11, 12)
# At frequency 8 there is no wait between steps: a fleer has had time for
# several, and a wanderer at 6 for a few decisions.
FRAMES = 300


def distance(a, b):
    return abs(a[0] - b[0]) + abs(a[1] - b[1])


def in_sight(sess, cell):
    """Whether an event on `cell` is on the console's screen or within two
    cells of it: `in_sight` in `walk_by_type.s`."""
    def along(where, camera, size):
        low, high = sess.console.ram(sess.symbol(camera) & 0x1FFFF, 2)
        return -32 <= where - (low | high << 8) <= size + 32
    return (along(cell[0] * 16 + 8, "camera_x", 256)
            and along(cell[1] * 16 + 16, "camera_y", 224))


def _cells(sess, indices):
    return {i: event_cell(sess, i) for i in indices}


# What the walkers' draws start from on the map: whatever the boot gives, and
# one, found by trying, whose third fleer always has room for its next step.
# It is written into the ROM's `walk_rng`: no play gives a draw on request.
DRAWS = (None, 0x4E22)


@pytest.mark.parametrize("draws", DRAWS, ids=["as-it-comes", "always-stepping"])
def test_the_walkers_in_sight_walk_and_the_ones_out_of_it_give_way(core, draws):
    sess = guided(core, "Flight", FLIGHT)
    if draws is not None:
        sess.console.write_ram(sess.symbol("walk_rng") & 0x1FFFF,
                               draws.to_bytes(2, "little"))
    hero = sess.cell()
    before = _cells(sess, FLEEING)
    at(sess, FRAMES)
    assert sess.cell() == hero, "the hero moved: %s" % (sess.cell(),)
    after = _cells(sess, FLEEING)
    stood = [i for i in FLEEING
             if distance(after[i], hero) <= distance(before[i], hero)]
    assert not stood, (
        "in %d ticks these that flee did not get farther from the hero at "
        "%s: %s" % (FRAMES, hero, {i: (before[i], after[i]) for i in stood}))
    # East, along the bottom row, until the wanderers are in sight and the
    # ones that fled are not: they give their slots back.
    sess.run(40, holding=("down",))
    for _ in range(400):
        if sess.cell()[0] >= 34:
            break
        sess.advance("right")
    assert sess.cell()[0] >= 34, "the hero did not get east: %s" % (sess.cell(),)
    start = _cells(sess, WANDERERS)
    seen = {i: {start[i]} for i in WANDERERS}
    followed = set()
    for _ in range(FRAMES * 2):
        sess.advance()
        for i in WANDERERS:
            seen[i].add(event_cell(sess, i))
        followed |= {i for i, cell in _cells(sess, FLEEING).items()
                     if in_sight(sess, cell)}
    walked = [i for i in WANDERERS if len(seen[i]) > 1]
    # Eight is the walkers' share: two of the ten have none while all are
    # in sight. And one that flees runs ahead of the hero, east too: in
    # about half of the draws one is still in sight here, and keeps its
    # slot, as it should. Until 2026-12-17 this asked for eight whatever
    # they did, and the draws of one boot, always the same, gave it; they
    # changed the day the hub's events stopped wandering and drawing. With
    # one draw in two dozen it was still red until 2026-12-19, and rightly:
    # one out of sight that stepped every time it could never gave its slot.
    assert len(walked) >= 8 - len(followed), (
        "in %d ticks in sight of the wanderers only these walked: %s, with "
        "these that flee in sight too: %s" % (FRAMES * 2, walked, sorted(followed)))
