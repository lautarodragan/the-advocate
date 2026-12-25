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

What is looked at is what the builder is about to read, on every tick the
picture is up, and the far RAM after `ANIMB_BUF` across each tick a row is
built on. Not the screen: under the picture nothing of the Blow is drawn.

Seen red with the tools before the change, in snes9x and in bsnes: the
list was the Curtain's tilemap.
"""

from workshop import arrived

BIG_ON = 1
# A tile's number in a row of blocks, and the byte that ends its list.
TILES = 64
END = 0x80
# A tile in the list: its number and its 32 bytes.
ENTRY = 33
# What the builder may write past `ANIMB_BUF` with a number up to 127.
BEYOND = 0x800


def _far(sess, name):
    return sess.symbol(name) & 0x1FFFF


def _row(sess):
    """`ANIMB_PREV`: where the last row built was decompressed, its bank at
    zero if none. Each row built goes to the place the one before is not
    in, so a change with a bank is a row built."""
    return tuple(sess.console.ram(_far(sess, "ANIMB_HAS") + 0x16, 3))


def _list(sess):
    """What `anim_row_build` would erase by: None if it has no row built,
    or the tiles' numbers of the list `ANIMB_PREV` points to, as its
    `erase` loop walks it, up to the first that is no tile's number."""
    low, high, bank = _row(sess)
    if bank == 0:
        return None
    assert bank == 0x7F, "ANIMB_PREV's bank is $%02X" % bank
    where = 0x10000 + (low | (high << 8))
    numbers = []
    for _ in range(sess.symbol("ANIM_B_FRAME_MAX") // ENTRY + 1):
        number = sess.console.ram(where, 1)[0]
        if number >= END:
            return numbers
        numbers.append(number)
        if number >= TILES:
            return numbers
        where += ENTRY
    numbers.append(None)        # no end within the longest list there is
    return numbers


def _beyond(sess):
    return bytes(sess.console.ram(
        _far(sess, "ANIMB_BUF") + sess.symbol("ANIM_B_BYTES"), BEYOND))


def test_a_row_built_after_a_big_picture_erases_only_its_own(core):
    sess = arrived(core, "animation-under-a-big-picture")
    sess.until("the Blow on", lambda: sess.byte("ANIMB_ACTIVE"), 200)
    sess.until("a row of the Blow built", lambda: _list(sess) is not None,
               30)
    sess.until("the Curtain up", lambda: sess.byte("BIG_FLAGS") & BIG_ON,
               60)
    built = 0
    while sess.byte("BIG_FLAGS") & BIG_ON:
        numbers = _list(sess)
        assert numbers is None or (
            None not in numbers and all(n < TILES for n in numbers)), (
            "tick %d, with the Curtain up: the next row built would erase "
            "the one before by a list that is not one, %r" % (
                sess.tick, numbers))
        before = _beyond(sess)
        row = _row(sess)
        sess.advance()
        if _row(sess)[2] and _row(sess) != row:
            built += 1
            after = _beyond(sess)
            changed = [i for i in range(BEYOND) if before[i] != after[i]
                       and after[i] == 0]
            # A row's erasing zeroes 32 bytes at a multiple of 32.
            runs = [i for i in changed if i % 32 == 0
                    and all(j in changed or before[j] == 0
                            for j in range(i, i + 32))
                    and any(before[j] for j in range(i, i + 32))]
            assert not runs, (
                "tick %d: building a row zeroed the far RAM after "
                "ANIMB_BUF at %s" % (sess.tick,
                                    ", ".join("+$%03X" % (BEYOND + i)
                                              for i in runs)))
        assert sess.tick < 400, "the Curtain never went"
    assert built >= 2, (
        "%d row(s) built with the Curtain up: the case no longer reaches "
        "what it is for" % built)
