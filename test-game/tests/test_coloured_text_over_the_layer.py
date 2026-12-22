"""A box without its window whose text changes colour, over the map's layer
above: the crowns and the roofs stay on the line, beside the letters.

The window without its background is the layer above's own plane, so it
carries the layer in its cells —see `test_message_layer_above.py`, which is
the same with a text of one colour—. In a cartridge whose boxes type
colours it does so only if the project asks for it, `[graphics]
layer_under_coloured_text`, here the cartridge's flag of the same name:
until 2026-12-20 such a game lost the layer on every line of text, and taro
saw The Longing Ribbon's walls go black.

Two maps, `coloured-over-layer`'s, one line of text each in the middle of
the screen, with a colour that takes the box's ink and another that goes
with the window's nearest:

* **The orchard**, map 740, a row of crowns: under its palette there is
  room for a copy with the text's colours, so a letter goes over the crown.
  Its second box is all white.
* **The bazaar**, map 741, a row of roofs, arches and statues, too many
  palettes for copies: a cell with letters goes over nothing, and the cells
  without letters keep the roofs.

**What is compared**: the screen with the box up, and then closed, against
the same screen before the first box: one from after would hide a colour
the box left changed. The hero stands still and nothing on the maps is animated,
so whatever is not a letter's cell nor the arrow has to be the same pixel,
all over the screen; and the goldens say how the letters' cells look.

Red without the cartridge's flag, on both maps: the crowns and the roofs
past the end of the text go. And the orchard was red until 2026-12-21 with
it: the box's ink went into the layer's own palettes too, not only into the
text's copies, and every crown on the screen kept it in its outline.

What it does not cover: a tint under coloured letters, which
`test_message_layer_above.py` has with one colour.
"""

from rm2k_snes_harness import MESSAGE_SHOWN, Session, golden

from play import walk_and_talk

CARTRIDGE = "coloured-over-layer"
ORCHARD, BAZAAR = 740, 741


def arrive(core, map_id):
    """The cartridge booted on the orchard, and through its path to the
    bazaar if that is `map_id`."""
    sess = Session(core, on=CARTRIDGE)
    sess.until("control in the orchard",
               lambda: sess.map_() == ORCHARD and sess.has_control(), 600)
    if map_id != ORCHARD:
        walk_and_talk(sess, "left")
        sess.until("control in the bazaar",
                   lambda: sess.map_() == map_id and sess.has_control(), 600)
    return sess


def shown(sess):
    sess.until("a box up", lambda: sess.byte("msg_open")
               and sess.byte("msg_state") == MESSAGE_SHOWN
               and not sess.byte("msg_upload"), 600)
    sess.run(4)


def closed(sess):
    sess.press("a")
    sess.until("the box closed", lambda: not sess.byte("msg_open"), 60)
    sess.run(4)


def its_own(sess):
    """The pixels that are the box's: the cells its letters ink, on its one
    line, and the arrow's two."""
    top = sess.symbol("PLACE_MIDDLE") + sess.symbol("WINDOW_BORDER")
    cells = sess.console.ram(sess._ram("LAYER_INK"),
                             sess.symbol("WINDOW_TEXT_COLS"))
    inked = [i for i, ink in enumerate(cells) if ink & 3]
    assert 10 < len(inked) < 28, "the line inks %s" % inked
    # The text starts a cell in from the screen's edge.
    letters = {(8 * (i + 1) + x, top + y)
               for i in inked for x in range(8) for y in range(16)}
    arrow = {(8 * sess.symbol("WINDOW_ARROW_COL") + x, top + 64 + y)
             for x in range(16) for y in range(sess.symbol("WINDOW_BORDER"))}
    return letters | arrow


def differing(a, b):
    """The pixels two screens differ in."""
    a, b = a.convert("RGB"), b.convert("RGB")
    pa, pb = a.load(), b.load()
    return {(x, y) for y in range(a.height) for x in range(a.width)
            if pa[x, y] != pb[x, y]}


def read_the_sign(core, map_id, name, boxes):
    """The map's sign read, `boxes` of them, each against the screen from
    before the first: only the letters' cells and the arrow change, and
    once closed, nothing."""
    sess = arrive(core, map_id)
    sess.walk_until_blocked("right")
    sess.run(8)
    before = sess.image()
    walk_and_talk(sess, "right")
    for box in range(boxes):
        shown(sess)
        up = sess.image()
        changed = differing(up, before)
        assert changed & its_own(sess), "no letter on box %d" % box
        lost = sorted(changed - its_own(sess))
        assert not lost, (
            "box %d changes %d pixels of the map outside its letters, the "
            "first at %s" % (box, len(lost), lost[0]))
        if box == 0:
            golden(name, up, core)
        closed(sess)
        left = differing(sess.image(), before)
        assert not left, "box %d leaves %d pixels changed" % (box, len(left))


def test_the_crowns_stay_beside_and_under_the_letters(core):
    """The orchard: a box in two colours, and one in none after it."""
    read_the_sign(core, ORCHARD, "coloured-over-the-orchard", 2)


def test_the_roofs_stay_beside_the_letters(core):
    """The bazaar, whose palettes have no room for the text's colours."""
    read_the_sign(core, BAZAAR, "coloured-over-the-bazaar", 1)
