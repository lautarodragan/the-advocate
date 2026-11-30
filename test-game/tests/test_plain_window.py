"""The message window over one colour: every line of a box over the same
background, which the cartridge carries once.

The window's text area is drawn line by line, and before its letters each
line gets its piece of the window's background —`prime_line` in the
runtime's `messages.s`—. Over the RTP's System, a gradient, every line's
piece is another, and the cartridge carries the four. Over a System whose
window is one colour, or a game's `[windows.background]`, the four are the
same, so the converter writes one and `prime_line` copies it under all of
them: `WINDOW_BACKDROP_LINES` 1, a quarter of the bytes.

The test game draws with the RTP's System, so that side is every box of
`release`. This one is the other: the `plain-window` cartridge, the reading
room drawn with `Dusk` from the start —its `system` key in
`advocate.toml`—, whose window is one flat colour; it starts at the
outfitter's, whose gate leads there. The notice board, up
from where it boots, pins its three boxes with the window, at the top, in
the middle and at the bottom; each is looked at whole, and the lines'
background is asked to be one colour wherever no letter falls.

Until 2026-11-30 no cartridge assembled that side: A Blurred Line's
`release` was the only one, over `[windows.background]`, and its message
tests did not run on it.
"""

from collections import Counter

from rm2k_snes_harness import MESSAGE_SHOWN, Session, golden

from play import step, walk_and_talk

# `[cartridges.plain-window]` in `advocate.toml`.
CARTRIDGE = "plain-window"
READING_ROOM = 21
# Where the cartridge starts: see `test_shop_party.py`.
OUTFITTER = 54
PLACES = ("plain-window-up", "plain-window-middle", "plain-window-down")
# Where each of the three windows starts on the screen, its 80 lines: the
# top, the middle and the bottom of the 224, as `MessageOptions` places it.
TOPS = (0, 72, 144)
# The text area inside the frame: its four lines of sixteen, from eight
# pixels in, and the columns between the frame's sides.
FRAME = 8


def shown(sess, limit=600):
    sess.until("a box up", lambda: sess.byte("msg_open")
               and sess.byte("msg_state") == MESSAGE_SHOWN
               and not sess.byte("msg_upload"), limit)
    sess.run(30)


def test_the_window_is_one_colour_under_every_line(core):
    sess = Session(core, on=CARTRIDGE)
    sess.until("control at the outfitter's",
               lambda: sess.map_() == OUTFITTER and sess.has_control(), 600)
    # Down to the gate, which leads to the reading room where the guide
    # lands, facing the notice board.
    step(sess, "down", 6)
    sess.until("control in the reading room",
               lambda: sess.map_() == READING_ROOM and sess.has_control(), 600)
    walk_and_talk(sess, "up")
    for name, top in zip(PLACES, TOPS):
        shown(sess)
        image = sess.image().convert("RGB")
        pixels = image.load()
        # Each line's commonest colour is its background: the letters and
        # their shadow are a minority of a line's pixels.
        backgrounds = []
        for line in range(4):
            y0 = top + FRAME + 16 * line
            seen = Counter(pixels[x, y]
                           for y in range(y0, y0 + 16)
                           for x in range(FRAME, image.width - FRAME))
            backgrounds.append(seen.most_common(1)[0][0])
        assert len(set(backgrounds)) == 1, (
            "%s: the window's lines are not over one colour: %s"
            % (name, backgrounds))
        golden(name, sess.image(), core)
        sess.press("a")
