"""A battle animation that goes on, and another that starts, with a big
picture shown over them: the case `animation-under-a-big-picture`, on the
workshop.

`anim_row_build` starts by zeroing in `ANIMB_BUF` the tiles of the row it
built last, which it finds by walking again the list it decompressed then:
`ANIMB_PREV` points to it, in one of two places at the start of
`LZ2_BUFFER`. A tile's number is 0 to 63, and a byte with bit 7 set ends
the list. A big picture's load goes through that same start of
`LZ2_BUFFER` —its tilemap is decompressed there, the sprites it moves pass
through it—, so the list is gone, and the next row built would erase by
whatever the picture left: a byte from 64 to 127 zeroes 32 bytes of the
far RAM after `ANIMB_BUF`, which is somebody else's. So the load says the
list went, as every other writer of `LZ2_BUFFER` on a live map does, and
the animation sends its drawing again.

The Director starts the Blow on the hero without waiting, shows the
Curtain —a whole screen of one colour, a big picture— a tenth of a second
later, with the Blow on its first drawings, waits, plays the Blow again,
waited, under the picture, and erases it.

What is looked at is `ANIMB_BUF` after every row built, from the Blow's
first to the Curtain's going: it has to hold the tiles of that row's list
and nothing else, since what the row before left is what the erasing is
for; and the far RAM after it, across each tick a row is built on. Not the
screen: under the picture nothing of the Blow is drawn. The row that
matters is the one built on the tick the Curtain comes up, after its load.

Seen red with the runtime before the change, in snes9x and in bsnes: that
row kept tiles of the one before, erased by the Curtain's tilemap.
"""

from workshop import arrived

BIG_ON = 1
# A tile's number in a row of blocks, and the byte that ends its list.
TILES = 64
END = 0x80
TILE = 32
# What the builder may write past `ANIMB_BUF` with a number up to 127.
BEYOND = 0x800


def _far(sess, name):
    return sess.symbol(name) & 0x1FFFF


def _row(sess):
    """`ANIMB_PREV`: where the last row built was decompressed, its bank at
    zero if none. Each row built goes to the place the one before is not
    in, so a change with a bank is a row built."""
    return tuple(sess.console.ram(_far(sess, "ANIMB_HAS") + 0x16, 3))


def _tiles(sess):
    """The list `ANIMB_PREV` points to: each tile's number and its bytes."""
    low, high, bank = _row(sess)
    assert bank == 0x7F, "ANIMB_PREV's bank is $%02X" % bank
    where = 0x10000 + (low | (high << 8))
    tiles = {}
    for _ in range(sess.symbol("ANIM_B_FRAME_MAX") // (1 + TILE) + 1):
        number = sess.console.ram(where, 1)[0]
        if number >= END:
            return tiles
        assert number < TILES, "a row's list with a tile %d" % number
        tiles[number] = bytes(sess.console.ram(where + 1, TILE))
        where += 1 + TILE
    raise AssertionError("a row's list with no end")


def _buffer(sess):
    return bytes(sess.console.ram(_far(sess, "ANIMB_BUF"),
                                  sess.symbol("ANIM_B_BYTES")))


def _beyond(sess):
    return bytes(sess.console.ram(
        _far(sess, "ANIMB_BUF") + sess.symbol("ANIM_B_BYTES"), BEYOND))


def test_a_row_built_after_a_big_picture_erases_only_its_own(core):
    sess = arrived(core, "animation-under-a-big-picture")
    sess.until("the Blow on", lambda: sess.byte("ANIMB_ACTIVE"), 200)
    built = under = 0
    up = False
    while not up or sess.byte("BIG_FLAGS") & BIG_ON:
        before = _beyond(sess)
        row = _row(sess)
        sess.advance()
        up = up or bool(sess.byte("BIG_FLAGS") & BIG_ON)
        assert sess.tick < 400, "the Curtain never came, or never went"
        if not _row(sess)[2] or _row(sess) == row:
            continue
        built += 1
        under += up
        tiles = _tiles(sess)
        buffer = _buffer(sess)
        stale = [n for n in range(TILES)
                 if buffer[n * TILE:(n + 1) * TILE]
                 != tiles.get(n, bytes(TILE))]
        assert not stale, (
            "tick %d, the Curtain %s: the row built holds tiles that are "
            "not its list's, %r" % (sess.tick, "up" if up else "not up",
                                    stale))
        after = _beyond(sess)
        # The far RAM after the buffer is somebody's, and changes on its
        # own: what the erasing does to it is zero 32 bytes at a multiple
        # of 32.
        zeroed = [i for i in range(0, BEYOND, TILE)
                  if any(before[i:i + TILE]) and not any(after[i:i + TILE])]
        assert not zeroed, (
            "tick %d: building a row zeroed the far RAM after ANIMB_BUF at "
            "%s" % (sess.tick, ", ".join("+$%03X" % (BEYOND + i)
                                         for i in zeroed)))
    # The one built on the tick the Curtain comes up, and the Blow's first
    # under it.
    assert under >= 2, (
        "%d row(s) built with the Curtain up, of %d: the case no longer "
        "reaches what it is for" % (under, built))
