"""Two dozen tiles changed at once: the mosaic, map 560, whose event turns
twenty-four tiles of the grass into planks, one `TileSubstitution` each, and
then the planks into stones, with a plank and a stone beside them that were
always there.

A block each, so the console's substitution table has a pair per tile: 24
after the first round and 25 after the second, whose one command changes the
value of all of them. Until 2026-12-19 the table held 16, and the converter
stopped a game with a map that could ask for more: Unterwegs in
Düsterburg's ghost cave changes 22.

Read off the screen, in snes9x and in bsnes: each cell is the plank's, and
then the stone's.
"""

from play import boot, go_to

MOSAIC = 560
STEP = 3070
TILES = [(4 + k % 12, 4 + 2 * (k // 12)) for k in range(24)]
PLANK, STONE = (4, 8), (6, 8)


def cell(sess, image, place):
    """The 16x16 pixels of a map cell on the screen."""
    x, y = place
    left = x * 16 - sess.word("camera_x")
    top = y * 16 - sess.word("camera_y")
    return image.crop((left, top, left + 16, top + 16)).tobytes()


def test_two_dozen_tiles_change_and_change_again(core):
    sess = boot(core)
    go_to(sess, "Mosaic")
    sess.until("the mosaic", lambda: sess.map_() == MOSAIC, 900)
    sess.until("the planks", lambda: sess.variable(STEP) == 1, 900,
               seen=True)
    image = sess.image().convert("RGB")
    plank, stone = (cell(sess, image, p) for p in (PLANK, STONE))
    assert plank != stone
    wrong = [t for t in TILES if cell(sess, image, t) != plank]
    assert not wrong, "not planks: %r" % wrong
    sess.until("the stones", lambda: sess.variable(STEP) == 2, 900,
               seen=True)
    image = sess.image().convert("RGB")
    wrong = [t for t in TILES + [PLANK] if cell(sess, image, t) != stone]
    assert not wrong, "not stones: %r" % wrong
