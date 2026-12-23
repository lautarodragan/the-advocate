"""A jump lands on a cell that lets anybody in from one side at least.

RM2k's `CheckOrMakeWayEx` asks a jumping character's landing with the four
sides at once, `bit = Down | Up | Left | Right`, and `IsPassableTile` asks
`(passages & bit) != 0`: **any** of them is enough, whichever way the jump
comes. Until 2026-12-23 the ROM's `can_fall` asked for the four, so a jump
onto a ledge —a tile closed on one side— was skipped. LISA: The First's
"Tricky Rick" tape, its map 43, is a cave of such ledges with no other way
out, and the hero stood at the edge of the first one for good.

The ledge, map 810: the edge at (10, 7) throws the hero three cells down,
and the hopper at (13, 5) jumps two when talked to. Both land on tile
10001, whose passability in this map's ChipSet is 7: every side but up,
which is the one they come from. That a cell closed on the four sides still
stops a jump is `test_blocked_jump.py`'s and `test_jump_through.py`'s.
"""

from play import boot, go_to

LEDGE = 810
HOPPER = 1


def on_the_ledge(core):
    sess = boot(core)
    go_to(sess, "Ledge")
    sess.until("control on the ledge",
               lambda: sess.map_() == LEDGE and sess.has_control(), 600)
    return sess


def test_the_hero_lands_on_a_tile_closed_from_above(core):
    sess = on_the_ledge(core)
    seen = []
    for _ in range(120):
        # Down only to the edge: past it, whoever walks down was not thrown.
        sess.advance(*(["down"] if sess.cell()[1] < 7 else []))
        if not seen or seen[-1] != sess.cell():
            seen.append(sess.cell())
    assert seen[-1] == (10, 10), (
        "the hero did not land on the ledge: he went through %s" % seen)
    assert (10, 8) not in seen and (10, 9) not in seen, "he walked: %s" % seen


def test_an_event_lands_on_a_tile_closed_from_above(core):
    sess = on_the_ledge(core)
    assert sess.event(HOPPER) == (13, 5)
    sess.walk_until_blocked("right")
    # Along the hopper's row, whatever is left to it.
    while sess.cell()[1] < 5:
        sess.advance("down")
    sess.run(8)
    sess.walk_until_blocked("left")
    assert sess.cell() == (14, 5), "the hero is not beside the hopper"
    sess.press("a")
    seen = [sess.event(HOPPER)]
    for _ in range(90):
        sess.advance()
        if seen[-1] != sess.event(HOPPER):
            seen.append(sess.event(HOPPER))
    assert seen == [(13, 5), (13, 7)], (
        "the hopper went through %s and not from one cell to the other"
        % seen)
