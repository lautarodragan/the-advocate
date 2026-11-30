"""A box without its window over the map's layer above: the layer stays on
screen beside the letters and under them, as RM2k draws it.

The window is BG2, the layer above's own background. It takes BG2 only on
the bands it draws its cells on —the lines of text—, and on those it
carries the layer itself in its cells —see `runtime/message_layer.s` in
the tools, which the converter assembles only for a cartridge with a map
like this one, `layer_text_on`—, so with the box up every pixel of the
window's lines is the map's as it was without it, or one of the text's
colours. The arrow of a box waiting for a key is two objects, or the
window's own cells on a map that keeps it there: either way the bottom row
is the map's but for the arrow's sixteen columns, where it blinks.

The reading room's grove sign, map 21, right from where the guide lands,
on the `no-ink` cartridge —the reading room alone: in a cartridge whose
boxes type a colour the layer is not carried, see `advocate.toml`—:
three boxes in the middle of the screen without the window, over the
crowns of the grove's trees, which are its layer above. A one-line box;
then a three-line one; then, under a sepia tint —(100, 60, 0) with
saturation 0, a memory's—, another, whose letters are not tinted, as RM2k
leaves the window out of the screen's tone. The letters over a crown are
composed in the layer's palette, so that is what says the tint skips their
entries: the letters under the sepia are in the colours they are without
it.

**What is compared**: the screen with the box up against the screen with
it closed, a moment before it opens or after it closes: the hero stands
still in front of the sign, and the grove has no animated tile.

Red before 2026-10-18, when the window took BG2 on its eighty lines: the
tops of the trees went missing. Red before 2026-11-14, when on the lines
with text it took the whole width: the crowns beside and under the
letters went, and the grass under them showed. These were A Blurred
Line's `test_message_layer_above.py` and `test_message_window_golden.py`'s
last test, over made-up pages on its maps 5 and 6, until 2026-11-29.
"""

import pytest

from rm2k_snes_harness import MESSAGE_SHOWN, Session, core_name

from play import walk_and_talk

# The reading room alone, on a cartridge whose boxes type no colour: see
# `[cartridges.no-ink]` in `advocate.toml`.
CARTRIDGE = "no-ink"
READING_ROOM = 21


def at_the_grove_sign(core):
    """The no-ink cartridge booted on the reading room, where the guide
    lands, and talking to the grove sign on the right."""
    sess = Session(core, on=CARTRIDGE)
    sess.until("control in the reading room",
               lambda: sess.map_() == READING_ROOM and sess.has_control(), 600)
    walk_and_talk(sess, "right")
    return sess


def shown(sess, limit=600):
    sess.until("a box up", lambda: sess.byte("msg_open")
               and sess.byte("msg_state") == MESSAGE_SHOWN
               and not sess.byte("msg_upload"), limit)


def above_tile(sess, x, y):
    """The layer above's tile under screen pixel (x, y), 0 if none."""
    mx = (sess.word("camera_x") + x) // 8 % 64
    my = (sess.word("camera_y") + y) // 8 % 32
    word = (sess.symbol("VRAM_ABOVE_MAP") + (0x400 if mx >= 32 else 0)
            + my * 32 + mx % 32)
    return sess.console.vram(word, 1)[0] & 0x3FF


def rgb(sess):
    image = sess.image().convert("RGB")
    return image.load(), image.width


def test_a_single_line_takes_the_layer_only_where_it_writes(core):
    """The one-line box: on the window's lines without text the screen is
    the same as with it closed, and on the bottom row too but for the
    arrow's columns, where it blinks."""
    sess = at_the_grove_sign(core)
    shown(sess)
    sess.run(30)
    # A whole blink and then some: RM2k's is forty frames, twenty up.
    frames = []
    for _ in range(48):
        sess.run(1)
        frames.append(rgb(sess)[0])
    sess.press("a")
    sess.run(20)
    assert not sess.byte("msg_open"), "A did not close the box"
    closed, width = rgb(sess)

    def differ(a, rows, columns=range(width)):
        return [y for y in rows if any(a[x, y] != closed[x, y] for x in columns)]

    # The window's bands, from where it starts: the frame's row, four
    # lines of sixteen and the bottom row. The text is on the first line.
    top = sess.symbol("PLACE_MIDDLE")
    border = sess.symbol("WINDOW_BORDER")
    text = range(top + border, top + border + 16)
    off_the_text = (list(range(top, top + border))
                    + list(range(top + border + 16, top + border + 64)))
    bottom = range(top + border + 64, top + 2 * border + 64)
    arrow_x = sess.symbol("WINDOW_ARROW_COL") * 8
    arrow = range(arrow_x, arrow_x + 16)
    beside = [x for x in range(width) if x not in arrow]
    up = frames[0]
    assert differ(up, text), "the line of text is not on screen"
    lost = differ(up, off_the_text)
    assert not lost, (
        "the window took the layer above on %d lines without text, from %d "
        "to %d" % (len(lost), lost[0], lost[-1]))
    for k, a in enumerate(frames):
        lost = differ(a, bottom, beside)
        assert not lost, (
            "%d frames into the blink the window took the layer above on %d "
            "lines of its bottom row, beside the arrow" % (k, len(lost)))
    shown_on = [k for k, a in enumerate(frames) if differ(a, bottom, arrow)]
    assert shown_on, "the arrow is never up"
    assert len(shown_on) < len(frames), "the arrow does not blink"


def the_layer_beside_and_under(sess, closed, untinted=None, lines=3):
    """The box up against `closed`, on the bands of its lines with text and
    on its bottom row: every pixel the map's or a letter's, some letters on
    a tile of the layer above, and, under the tint, the letters in the same
    colours as without it, `untinted`. Returns the letters' colours."""
    up, width = rgb(sess)
    top = sess.symbol("PLACE_MIDDLE") + sess.symbol("WINDOW_BORDER")
    rows = [y for k in range(lines) for y in range(top + 16 * k, top + 16 * k + 16)]
    # The text's colours: what changed where the layer has nothing.
    ink = {up[x, y] for y in rows for x in range(width)
           if up[x, y] != closed[x, y] and not above_tile(sess, x, y)}
    assert ink, "no letter changed a pixel over nothing"
    # The System's first text colour is a gradient of five rows, and the
    # shadow and the letters' white edge make seven.
    assert len(ink) <= 7, "more than the text's seven colours: %s" % sorted(ink)
    # RM2k does not tint the window: under the sepia the letters keep the
    # colours they have without it.
    if untinted is not None:
        assert ink <= untinted, (
            "the text's colours are tinted: %s" % sorted(ink - untinted))
    lost = [(x, y) for y in rows for x in range(width)
            if up[x, y] != closed[x, y] and up[x, y] not in ink]
    under = [(x, y) for (x, y) in lost if above_tile(sess, x, y)]
    assert not lost, (
        "%d pixels of the text's lines are neither the map's nor the text's, "
        "%d of them on the layer above; the first at %s" % (
            len(lost), len(under), lost[0]))
    inked_on_layer = [(x, y) for y in rows for x in range(width)
                      if up[x, y] in ink and up[x, y] != closed[x, y]
                      and above_tile(sess, x, y)]
    assert inked_on_layer, "no letter falls on the layer above"
    # And the window's bottom row: the map's but for the arrow's two
    # cells, which blink.
    arrow = sess.symbol("WINDOW_ARROW_COL") * 8
    bottom = range(top + 64, top + 64 + sess.symbol("WINDOW_BORDER"))
    beside = [(x, y) for y in bottom for x in range(width)
              if not arrow <= x < arrow + 16 and up[x, y] != closed[x, y]]
    assert not beside, (
        "%d pixels of the window's bottom row are not the map's, the first "
        "at %s" % (len(beside), beside[0]))
    return ink


@pytest.mark.xfail(strict=True, reason=(
    "eight pixels of a crown's dark outline, inside two cells with letters, "
    "come out the crown's green: the draft "
    "`a-crown-s-outline-turns-green-under-a-box-s-letters`, in "
    "the-advocate-work"))
def test_the_layer_shows_beside_and_under_the_text(core):
    """The three-line boxes, untinted and then under the sepia: each
    against the screen taken in the second the sign waits before it.

    On snes9x alone: which tile of the layer is under a pixel is read from
    the VRAM, which bsnes does not expose."""
    if core_name(core) == "bsnes":
        pytest.skip("bsnes does not expose the VRAM")
    sess = at_the_grove_sign(core)
    shown(sess)
    untinted = None
    for tinted in (False, True):
        sess.press("a")
        # The sign waits a second before the next box —and, for the tinted
        # one, tints the screen at once after the first second and waits
        # another—: the closed screen is taken in the last of them.
        sess.until("the box closed", lambda: not sess.byte("msg_open"), 300)
        sess.run(80 if tinted else 20)
        assert not sess.byte("msg_open"), "the next box opened too soon"
        if tinted:
            assert sess.byte("tint_s") != sess.symbol("TINT_NEUTRAL"), (
                "the screen is not tinted yet")
        closed, _ = rgb(sess)
        shown(sess)
        sess.run(4)
        ink = the_layer_beside_and_under(sess, closed, untinted)
        untinted = untinted or ink
