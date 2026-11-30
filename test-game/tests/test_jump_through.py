"""Whoever walks through walls lands anywhere, jumping too.

`Game_Map::CheckOrMakeWayEx` cuts with `if (self.GetThrough()) return true;`
as soon as it passes the map-bounds check, **before** looking at the
cell's passability, and a route's jump goes through there:
`BeginMoveRouteJump` calls `MakeWay(begin_x, begin_y, x, y)`. The ROM's
`can_fall` looked at passability and nothing else, so a jump to a closed
cell was skipped even with `walk_everywhere` on.

The chapel's hopper, at (14, 11), is talked to from above: his page's
route turns walking through walls on and jumps two cells down, onto the
bottom wall, (14, 13), which nobody can step on.

It was A Blurred Line's `tests/rpgmaker/test_jump_passes_through.py`, in
the ports, until 2026-11-30: Core jumping from stone to stone in Manta's
memory, on its map 5, which no playthrough reaches, from a test page.
taro reported it on 2026-09-07 as Core moving on top of his little island
and never jumping.
"""

from play import boot, go_to, step

CHAPEL = 57
# The hopper is the chapel's fourth event.
HOPPER = 3
FROM = (14, 11)
TO = (14, 13)
# The cell between, which the jump goes over.
OVER = (14, 12)


def test_the_hopper_jumps_onto_the_wall(core):
    sess = boot(core)
    go_to(sess, "Chapel")
    sess.until("control on the chapel",
               lambda: sess.map_() == CHAPEL and sess.has_control(), 600)
    assert sess.event(HOPPER) == FROM
    # Down first: Nobody's friend stands right of the landing, and the door
    # is three below it.
    step(sess, "down", 2)
    step(sess, "right", 4)
    sess.walk_until_blocked("down")
    assert sess.cell() == (14, 10), "the hero is not above the hopper"
    for _ in range(6):
        sess.press("a")
        if sess.running_a_page() or sess.event(HOPPER) != FROM:
            break
    seen = [sess.event(HOPPER)]
    for _ in range(200):
        sess.advance()
        cell = sess.event(HOPPER)
        if cell != seen[-1]:
            seen.append(cell)
        if cell == TO:
            break
    assert TO in seen, (
        "the hopper never reached %s: he went through %s. The cell is closed, "
        "and the jump is skipped if walking through walls is not looked at"
        % (TO, seen))
    assert OVER not in seen, "he walked onto %s: it was not a jump" % (OVER,)
