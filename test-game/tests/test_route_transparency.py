"""A route's 40 and 41: the transparency of an event and of the hero.

RM2k keeps a level from 0 to 7 that 40 raises and 41 lowers, and draws the
character at opacity `(8 - level) * 32 - 1`; the console draws it while the
level is under 4 and hides it from there —see `ev_transparency` in
`far_npcs.s`—. The window, map 32, is the case: a tree drawn by four events
with the ChipSet's tiles, cells (9,6) to (10,7), over the starry panorama,
and five 40s each fade them so the stars show through. Until 2026-11-16 the
converter dropped 40 and 41.

`tree-fades` goes to the window, and its director waits, sends the four
tree events five 40s and the hero four, waits, and brings them all back
with as many 41s. It is looked at three times: before, faded and back. The
rows' +14 is the level the ROM keeps —one plus twice it—, and the tree's
32x32 pixels have to change when they fade and come back the same as
before. The faded frame is a golden too: there the panorama is what shows
in the tree's place, and the hero is not drawn.

It came from A Blurred Line's `tests/rpgmaker/test_route_transparency_golden.py`,
in the ports, on 2026-11-30, where the four events were the computer screen
of its map 2.
"""

from rm2k_snes_harness import golden

from arrival import arrived, at

CASE = "tree-fades"
WINDOW = 32
# The tree's four cells, which are its four events' too.
TREE = ((9, 6), (10, 6), (9, 7), (10, 7))
# The ticks from the arrival: before the first `Wait` ends, after the 40s
# and after the 41s. Each `Wait` is three seconds.
BEFORE, FADED, BACK = 60, 240, 420


def levels(sess):
    """The +14 of the rows on the tree's cells, in `TREE`'s order: 0 not
    drawn, otherwise one plus twice the transparency."""
    stride = sess.symbol("NPC_STRIDE")
    rows = sess.console.ram(sess._ram("npc_buf"), sess.word("npc_total"))
    found = {}
    for i in range(0, len(rows), stride):
        row = rows[i:i + stride]
        cell = ((row[0] | (row[1] << 8)) // 16, (row[2] | (row[3] << 8)) // 16)
        if cell in TREE:
            found[cell] = row[14]
    assert sorted(found) == sorted(TREE), (
        "the tree's four events have no rows: %s" % sorted(found))
    return [found[c] for c in TREE]


def tree(sess):
    """The tree's 32x32 pixels in the capture."""
    x = TREE[0][0] * 16 - sess.word("screen_x")
    y = TREE[0][1] * 16 - sess.word("camera_y")
    assert 0 <= x <= 256 - 32 and 0 <= y <= 224 - 32, (
        "the tree is not on screen: (%d, %d)" % (x, y))
    return sess.image().convert("RGB").crop((x, y, x + 32, y + 32)).tobytes()


def test_the_tree_fades_into_the_panorama_and_comes_back(core):
    sess = arrived(core, CASE, WINDOW)
    at(sess, BEFORE)
    assert levels(sess) == [1] * 4, levels(sess)
    assert sess.byte("hero_transp") == 0
    whole = tree(sess)

    at(sess, FADED)
    assert levels(sess) == [1 + 2 * 5] * 4, (
        "five 40s leave each tile event at level 5: %s" % levels(sess))
    assert sess.byte("hero_transp") == 4, "four 40s leave the hero at 4"
    assert tree(sess) != whole, (
        "the tree faded and its pixels are the same: the events are still "
        "drawn over the panorama")
    golden("%s-%d" % (CASE, FADED), sess.image(), core)

    at(sess, BACK)
    assert levels(sess) == [1] * 4, (
        "five 41s bring each tile event back to 0: %s" % levels(sess))
    assert sess.byte("hero_transp") == 0
    assert tree(sess) == whole, "the tree came back other than it was"
