"""RPG Maker 2000 PLUS's `ShowWindow` as a list, drawn with a System that
tiles a pattern under its windows.

The study, map 100, on a cartridge of its own, `study`: an autostart
switches to `Paper` —`System/Paper.png`, the RTP's System with a 32x32
pattern under its windows, sixteen cells no two alike, tiled—, puts up a
title window and under it a list, `@window 2 0 32 256 192 cursor 2122`,
and reads the pad into variable 2121: down and up move variable 2122,
cancel takes both windows down and switches back.

What is looked at:

* **The pattern goes from the screen's corner**, cell by cell: in the rows
  of the list with no text, every pixel is the one 32 pixels to its left
  and 32 above it, and each cell's dot is where `Paper` has it for that
  cell of the screen —a cell drawn at the wrong place, or a window
  anchored at its own corner, moves the dots—. That holds across the two
  windows' seam too, at row 32.
* **The cursor follows the variable**: the System's cursor is under the
  first line after the windows come up, and under the second after a
  press down, within `CURSOR_FRAMES` of the variable and with nothing of
  the screen composed again; the line it left is the pattern again.
* **Cancel takes the windows down**: the map's room is back, and the
  message window is the starting System's.

And the two screens against goldens. What nobody checks: a list under a
message —the windows go when it opens and come back when it closes, as
any `ShowWindow`—, a list wider than its lines' cursor, a list over a
camera that moves, and the cursor's second drawing: the console draws one,
it does not blink.
"""

from rm2k_snes_harness import Session, golden

# `[cartridges.study]` in `advocate.toml`.
CARTRIDGE = "study"
STUDY = 100
CURSOR = 2122
# The list: under the title, 32 pixels down; its frame and its lines.
LIST_TOP = 32
FRAME = 8
LINE = 16
LINES = 4
# The pattern's dot in screen cell (c, r): at (2c, 2r) of the cell, c and r
# taken mod 4 —`System/Paper.png`—.
PERIOD = 32
# From the variable to the cursor on its new line, at most.
CURSOR_FRAMES = 4


def windows_up(sess, limit=600):
    """The windows on the screen with nothing of theirs still to compose,
    put up or read."""
    sess.until("the windows up and still",
               lambda: sess.byte("SW_SHOWN")
               and sess.byte("SW_CUR") == 0xFF
               and not sess.byte("SW_MAPDIRTY")
               and not sess.byte("SW_PUT")
               and not sess.byte("SW_READ")
               and not sess.byte("SW_UPLOAD"), limit)
    sess.run(10)


def line_box(line):
    """The list's line `line`, from 0, as (x0, y0, x1, y1) on the screen."""
    y0 = LIST_TOP + FRAME + LINE * line
    return FRAME, y0, 256 - FRAME, y0 + LINE


def colours_in(image, box):
    x0, y0, x1, y1 = box
    px = image.load()
    return {px[x, y] for y in range(y0, y1) for x in range(x0, x1)}


def pattern_colours(image):
    """The colours of the list's empty rows: its pattern's, and no more."""
    x0, _, x1, _ = line_box(0)
    y0 = line_box(LINES)[1]
    return colours_in(image, (x0, y0, x1, 224 - FRAME))


def assert_the_pattern_goes_from_the_screen(image):
    px = image.load()
    # The empty rows of the list, under its last line and over its frame.
    y0 = line_box(LINES)[1]
    for y in range(y0, 224 - FRAME):
        for x in range(FRAME, 256 - FRAME):
            if x - PERIOD >= FRAME:
                assert px[x, y] == px[x - PERIOD, y], (x, y)
            if y - PERIOD >= y0:
                assert px[x, y] == px[x, y - PERIOD], (x, y)
    # Each cell's dot, the darkest pixel of the cell, where the screen's
    # cell says.
    for cy in range(y0 // 8, (224 - FRAME) // 8):
        for cx in range(FRAME // 8, (256 - FRAME) // 8):
            cell = [(px[cx * 8 + i, cy * 8 + j], (i, j))
                    for j in range(8) for i in range(8)]
            darkest = min(cell, key=lambda p: sum(p[0]))[1]
            assert darkest == (cx % 4 * 2, cy % 4 * 2), (cx, cy, darkest)


def lit(image, line, pattern):
    """Whether the cursor is under line `line`: its left end is in the
    cell the list leaves before the text, where only the pattern is
    otherwise."""
    _, y0, _, y1 = line_box(line)
    return bool(colours_in(image, (FRAME, y0, FRAME + 8, y1)) - pattern)


def test_a_list_follows_its_variable_over_a_pattern(core):
    sess = Session(core, on=CARTRIDGE)
    sess.until("the study", lambda: sess.map_() == STUDY, 600)
    windows_up(sess)
    image = sess.image().convert("RGB")
    assert_the_pattern_goes_from_the_screen(image)
    pattern = pattern_colours(image)
    assert sess.variable(CURSOR) == 1
    assert lit(image, 0, pattern), "the cursor is not on the first line"
    assert not lit(image, 1, pattern)
    golden("show-window-list-first", sess.image(), core)

    sess.press("down")
    sess.until("the variable on the second line",
               lambda: sess.variable(CURSOR) == 2, 300)
    # Its two lines only, straight to their tiles —`sw_cursor_fast`—: the
    # cursor on the new one after its two lines' composing and their
    # vblank, and nothing of the screen put up again. From a one-frame
    # press, on both cores, the whole text again, read and put, took 15
    # frames to the cursor on its new line; this, 2 (2026-12-15).
    #
    # And the two lines go up in the same vblank: no frame shows the cursor
    # on both, or on none. The new line first had both lit for the frames
    # the old one took, which taro saw in Zounds' notebook (2026-12-15).
    for frame in range(CURSOR_FRAMES + 1):
        assert not sess.byte("SW_MAPDIRTY") and not sess.byte("SW_READ"), (
            "the cursor's move composed the screen again, frame %d" % frame)
        image = sess.image().convert("RGB")
        on = [lit(image, line, pattern) for line in (0, 1)]
        assert on != [True, True], "both lines lit, frame %d" % frame
        assert on != [False, False], "no line lit, frame %d" % frame
        if on[1]:
            break
        sess.run(1)
    else:
        raise AssertionError("the cursor is not on the second line %d frames"
                             " after the variable" % CURSOR_FRAMES)
    for frame in range(30):
        image = sess.image().convert("RGB")
        assert [lit(image, line, pattern) for line in (0, 1)] == [False, True], (
            "the cursor is not on the second line alone, frame %d after"
            % frame)
        sess.run(1)
    windows_up(sess)
    image = sess.image().convert("RGB")
    assert_the_pattern_goes_from_the_screen(image)
    assert not lit(image, 0, pattern), "the cursor stayed on the first line"
    assert lit(image, 1, pattern), "the cursor is not on the second line"
    golden("show-window-list-second", sess.image(), core)

    sess.press("b")
    sess.until("the windows down", lambda: not sess.byte("SW_SHOWN"), 600)
    sess.until("control", sess.has_control, 600)
