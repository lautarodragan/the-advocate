"""A title in a file of the whole screen, over the map: the marquee, map 420,
and the playhouse, 421.

Desert Nightmare's intro shows five titles over a road, each two lines or
one in a 320x240 file of its transparent colour. A file that size goes in
the background layer, which hides the map, unless it is cut into sixteen
objects or fewer, and two of the five were cut into more, by where their
letters fall on the grid of blocks: they showed over black. Since
2026-12-18 one that RM2k shows over the map is cut where it falls best and
goes over it, if the map loses nothing for it: see `over_map` in
rm2k-snes/convert/src/pictures.rs and `picture_over_map` in Wally.

* **The marquee** fades `Marquee`, two lines of block letters, in over the
  grass, and takes it away as that game does: three copies of it at 75, 50
  and 25 % slide down as they all fade. They are four numbers with the same
  tiles and the objects of four. One golden, the title whole. The slide is
  asked about and not drawn: the console's blend rounds a step apart on the
  two cores.
* **The playhouse** shows the same title on a map whose `Tapestry`, 384
  sprite tiles, leaves it no room. The tapestry is drawn, as if there were
  no title; the title goes in the background layer, with the map hidden, and
  the map comes back when it is erased. Two goldens.

Seen red with the tools before the change: the marquee's title was a big
picture, over black.
"""

from rm2k_snes_harness import golden

from arrival import guided

MARQUEE = 420
PLAYHOUSE = 421
SLOTS = 16
BIG_ON = 0x01


def far(sess, name, count):
    return sess.console.ram(sess._ram(name), count)


def shown(sess):
    """The transparency of each small picture up, the highest number
    first."""
    none = sess.symbol("PIC_NONE")
    return [t for image, t in zip(far(sess, "PIC_IMG", SLOTS),
                                  far(sess, "PIC_TRANS", SLOTS))
            if image != none]


def big(sess):
    return far(sess, "BIG_FLAGS", 1)[0] & BIG_ON


def test_a_title_goes_over_the_map_and_so_do_its_copies(core):
    sess = guided(core, "Marquee", MARQUEE)
    sess.until("the title whole", lambda: shown(sess) == [0], 120)
    sess.advance()
    assert not big(sess), "the title is in the background layer"
    golden("title-over-the-map", sess.image(), core)

    sess.until("its three copies", lambda: len(shown(sess)) == 4, 120)
    sess.until("the copies halfway", lambda: shown(sess)[1] >= 60, 120)
    assert not big(sess), "a copy is in the background layer"
    tops = far(sess, "PIC_Y", 2 * 4)
    tops = [int.from_bytes(tops[k:k + 2], "little") for k in range(0, 8, 2)]
    assert tops[0] < tops[1] < tops[2] < tops[3], (
        "the copies do not slide down one after another: %s" % tops)

    sess.until("all of them erased", lambda: not shown(sess), 300)
    sess.until("control back", sess.has_control, 60)


def test_a_title_the_map_has_no_room_for_costs_it_nothing(core):
    sess = guided(core, "Playhouse", PLAYHOUSE)
    sess.until("the tapestry", lambda: shown(sess) == [0], 120)
    sess.advance()
    assert not big(sess)
    golden("tapestry-over-the-map", sess.image(), core)

    sess.until("the title in the background layer", lambda: big(sess), 300)
    sess.run(80)
    assert big(sess)
    golden("title-over-black", sess.image(), core)

    sess.until("the map back", lambda: not big(sess), 300)
    sess.until("control back", sess.has_control, 300)
    assert not shown(sess)
