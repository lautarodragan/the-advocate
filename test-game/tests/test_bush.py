"""A terrain's bush depth where the console cannot draw it: the thicket.

Terrain 5, the Thicket, has `bush_depth` "third": RM2k draws the lowest
third of a character standing on it at half its opacity. The console draws
the hero's last tile row again as objects in a palette of 4 to 7 holding a
copy of the hero's, and mixes them with the colour math —see `bush_oam` in
`runtime/terrain_steps.s`, and the ports' `test_book_of_three_bush.py` and
`test_vampires_dawn_bush.py`, where it is drawn—. But the colour math mixes
**every** object in palettes 4 to 7, so it only does it on a map whose
characters fit in 0 to 3.

The thicket, map 40, is not one: six folk along the top, each a character
of its own, and the hero make seven palettes, and mixing would turn the
folk in 4 to 6 half transparent too while the hero stands in the thicket.
So the hero's feet stay opaque there, and that is what this guards: with
one folk instead of six, measured on 2026-11-30, the bush's four objects
come out in palette 4 in front of the hero and this goes red. Row 7
is grass from x 13 to the east and thicket from x 12 to the west; the
guide's "Thicket" leaves the hero on the grass, facing it.

It was A Blurred Line's, on its map 5's forest and `test-special`'s test page
`party-11-12-13`, until 2026-11-30.
"""

from play import boot, go_to

THICKET = 40
GRASS = (13, 7)
BUSH = (12, 7)


def objects(sess):
    """The OAM the ROM built, as (x, y, tile, palette, big) per object."""
    low = sess.console.ram(sess.cartridge.symbols["oam"], 512)
    high = sess.console.ram(sess.cartridge.symbols["oam_high"], 32)
    out = []
    for i in range(128):
        bits = high[i >> 2] >> ((i & 3) * 2)
        x = low[4 * i] | (bits & 1) << 8
        attr = low[4 * i + 3]
        out.append((x, low[4 * i + 1], low[4 * i + 2], (attr >> 1) & 7,
                    bool(bits & 2)))
    return out


def test_the_thicket_of_a_map_with_seven_palettes_leaves_the_feet_whole(core):
    sess = boot(core)
    go_to(sess, "Thicket")
    sess.until("control in the thicket", sess.has_control, 600)
    assert (sess.map_(), sess.cell()) == (THICKET, GRASS)
    big = [o for o in objects(sess) if o[4] and o[1] < 224]
    assert len({o[3] for o in big}) >= 7, (
        "the map's characters take palettes %s: this no longer looks at a "
        "map past palette 3" % sorted({o[3] for o in big}))
    for _ in range(8):
        sess.advance("left")
        if sess.cell() == BUSH:
            break
    sess.advance()
    sess.console.run(40)
    assert sess.cell() == BUSH, sess.cell()

    oam = objects(sess)
    hero = [i for i, o in enumerate(oam) if o[2] == 0 and o[4]]
    assert hero, "no 32x32 object with tile 0: where is the hero?"
    pieces = [o for o in oam[:hero[0]] if not o[4]]
    assert not pieces, "the hero carries %r in front" % (pieces,)
    assert sess.byte("BUSH_SLOT") == 0, (
        "the bush took palette %d" % sess.byte("BUSH_SLOT"))
