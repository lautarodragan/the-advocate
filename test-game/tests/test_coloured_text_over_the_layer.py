"""A box without its window whose text changes colour, over the map's layer
above: the crowns and the roofs stay on the line, beside the letters.

The window without its background is the layer above's own plane, so it
carries the layer in its cells —see `test_message_layer_above.py`, which is
the same with a text of one colour—. In a cartridge whose boxes type
colours it does so only if the project asks for it, `[graphics]
layer_under_coloured_text`, here the cartridge's flag of the same name:
until 2026-12-20 such a game lost the layer on every line of text, and taro
saw The Longing Ribbon's walls go black.

Two maps, `coloured-over-layer`'s, each with a line of text in the middle of
the screen in a colour that takes the box's ink and another that goes
with the window's nearest:

* **The orchard**, map 740, a row of crowns: under its palette there is
  room for a copy with the text's colours, so a letter goes over the crown.
  Two boxes all in white follow, one at the bottom with its text on the last
  line and one at the top.
* **The bazaar**, map 741, a row of roofs, arches and statues, too many
  palettes for copies: a cell with letters goes over nothing, and the cells
  without letters keep the roofs.

**What is compared**: the screen with the box up, and then closed, against
the same screen before the first box: one from after would hide a colour
the box left changed. The hero stands still and nothing on the maps is
animated, so whatever is not a letter's cell nor the arrow has to be the same pixel,
all over the screen; and the goldens say how the letters' cells look.

Red without the cartridge's flag, on both maps: the crowns and the roofs
past the end of the text go. And the orchard was red until 2026-12-21 with
it: the box's ink went into the layer's own palettes too, not only into the
text's copies, and every crown on the screen kept it in its outline. And its
last box, until that day in any game that carried the layer: its first line
and the arrow's row took the layer's cells read ahead at the end of the box
before it, from the bottom of the screen, and the crowns went.

**And with three inks**, the cartridge `three-inks`: the orchard's box has its
second colour as the first, a word of its own in the palette and in the
text's copies, and the same is asked of the map.

What it does not cover: a tint under coloured letters, which
`test_message_layer_above.py` has with one colour.
"""

from rm2k_snes_harness import MESSAGE_SHOWN, Session, golden

from play import walk_and_talk

CARTRIDGE = "coloured-over-layer"
ORCHARD, BAZAAR = 740, 741


def arrive(core, map_id, on=CARTRIDGE):
    """The cartridge booted on the orchard, and through its path to the
    bazaar if that is `map_id`."""
    sess = Session(core, on=on)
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


def its_own(sess, place, line):
    """The pixels that are the box's, at `place`: the cells its letters ink,
    on its one line with text, and the arrow's two."""
    top = sess.symbol(place) + sess.symbol("WINDOW_BORDER")
    cells = sess.console.ram(sess._ram("LAYER_INK"),
                             sess.symbol("WINDOW_TEXT_COLS"))
    inked = [i for i, ink in enumerate(cells) if ink & 3]
    assert 10 < len(inked) < 28, "the line inks %s" % inked
    # The text starts a cell in from the screen's edge.
    letters = {(8 * (i + 1) + x, top + 16 * line + y)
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


def read_the_sign(core, map_id, name, boxes, on=CARTRIDGE, inks=()):
    """The map's sign read, its `boxes` —their places and the line of each
    with text—, each against the screen from before the first: only the
    letters' cells and the arrow change, and once closed, nothing.
    `inks`, the colours that have one of their own in the first box."""
    sess = arrive(core, map_id, on)
    sess.walk_until_blocked("right")
    sess.run(8)
    before = sess.image()
    walk_and_talk(sess, "right")
    for box, (place, line) in enumerate(boxes):
        shown(sess)
        up = sess.image()
        changed = differing(up, before)
        own = its_own(sess, place, line)
        assert changed & own, "no letter on box %d" % box
        lost = sorted(changed - own)
        assert not lost, (
            "box %d changes %d pixels of the map outside its letters, the "
            "first at %s" % (box, len(lost), lost[0]))
        if box == 0:
            golden(name, up, core)
            drawn = {p for p in up.convert("RGB").get_flattened_data()}
            took = list(sess.console.ram(sess._ram("MSG_INK"), len(inks)))
            assert took == list(inks)
            for n, colour in enumerate(inks):
                # In the palette's order: the first ink's is the last.
                at = 2 * (sess.symbol("TEXT_INKS") - 1 - n)
                low, high = sess.console.ram(sess._ram("MSG_INK_WORD") + at, 2)
                word = low | high << 8
                assert word in {r >> 3 | g >> 3 << 5 | b >> 3 << 10
                                for r, g, b in drawn}, (
                    "colour %d is not on the screen" % colour)
        closed(sess)
        left = differing(sess.image(), before)
        assert not left, "box %d leaves %d pixels changed" % (box, len(left))


def test_the_crowns_stay_beside_and_under_the_letters(core):
    """The orchard: a box in two colours in the middle of the screen, and two
    in none after it, at the bottom, on its last line, and at the top."""
    read_the_sign(core, ORCHARD, "coloured-over-the-orchard",
                  [("PLACE_MIDDLE", 0), ("PLACE_BOTTOM", 3), ("PLACE_TOP", 0)])


def test_the_roofs_stay_beside_the_letters(core):
    """The bazaar, whose palettes have no room for the text's colours."""
    read_the_sign(core, BAZAAR, "coloured-over-the-bazaar",
                  [("PLACE_MIDDLE", 0)])


def test_a_second_colour_with_an_ink_of_its_own(core):
    """The orchard with three inks, the box's two colours each with one."""
    read_the_sign(core, ORCHARD, "three-inks-over-the-orchard",
                  [("PLACE_MIDDLE", 0), ("PLACE_BOTTOM", 3), ("PLACE_TOP", 0)],
                  on="three-inks", inks=(2, 4))
