"""The arrow of a box waiting for a key, and the bar of a `ShowChoice`'s
highlighted option: the two System drawings that RM2k's message window
puts on top of itself.

* **The arrow** is the bottom piece of the frame square, at the centre of
  the window's bottom edge, and it blinks: some twenty frames on and
  twenty off —easyrpg's `Window::Draw` and `Window::Update`, and measured
  in the 2015 RPG_RT with Wine—. It also shows without a background, over
  the map.
* **The bar** is the System's cursor, one line high, under the highlighted
  option; the options' text goes twelve pixels further in
  —`Window_Message::UpdateCursorRect` and `InsertNewLine`—. A face takes
  its side of the window off the bar.

The reading room's clerk, map 21, asked about the arrow —three boxes: at
the bottom, in the middle, and at the top without the window—, about the
bar —four options at the bottom with the window, and three at the top
without it— or about faces —the four options again, with Actor1's face on
the left and then on the right—.

Until 2026-10-04 there was no arrow, and the highlighted option carried a
">" in front. These were A Blurred Line's `test_arrow_and_bar_golden.py`,
over made-up pages —the faces' on a cartridge of their own, `test-faces`,
as the game carries none—, until 2026-11-29.
"""

import pytest

from rm2k_snes_harness import golden

from test_message_window import ARROW, BAR, FACES, asking_the_clerk


def is_open(sess, limit=300):
    """Ticks until the window is on screen and composed: the tick from which
    the arrow's start is counted, and from which a choice can be pressed."""
    sess.until("the window open and composed",
               lambda: sess.byte("msg_open") and not sess.byte("msg_state"),
               limit, seen=True)
    return sess


def choice_open(sess, limit=300):
    sess.until("the choice open", lambda: sess.byte("pick_active")
               and sess.box_up(), limit, seen=True)
    return is_open(sess)


# The ticks since the window opens: with the arrow on, and with the arrow
# off, twenty later. They fall far from the edges of the two stretches,
# which are twenty frames long: a tick that stretches does not cross them.
ON = 4
OFF = ON + 20
ARROWS = ("arrow-down", "arrow-middle", "arrow-up-no-background")


def test_the_arrow_wherever_the_window_is(core):
    """The arrow at the bottom centre of the window, at the bottom, in the
    middle, and without a background over the map. And at the bottom it
    blinks: twenty frames later it is not there, and another twenty later
    it is back, the window the first capture's, pixel by pixel."""
    sess = asking_the_clerk(core, ARROW)
    for name in ARROWS:
        is_open(sess)
        sess.run(ON)
        golden(name, sess.image(), core)
        if name == "arrow-down":
            lit = sess.image().tobytes()
            sess.run(OFF - ON)
            golden("arrow-down-off", sess.image(), core)
            sess.run(20)
            assert sess.image().tobytes() == lit, (
                "the arrow did not light up again forty frames later")
        sess.press("a")
        sess.until("the box closed", lambda: not sess.byte("msg_open")
                   or sess.byte("msg_state"), 300)


def test_the_bar(core):
    """The bar under the first option on opening and under the second after
    going down: the text does not move, and there is no arrow —a choice
    does not wait for just any key—. Then without a background, over the
    map, it wraps around: up from the first highlights the last."""
    sess = asking_the_clerk(core, BAR)
    choice_open(sess)
    golden("bar", sess.image(), core)
    sess.press("down")
    assert sess.byte("pick_sel") == 1, "down did not move the cursor"
    is_open(sess)
    golden("bar-second", sess.image(), core)
    sess.press("a")
    sess.until("the second choice", lambda: sess.byte("pick_active")
               and sess.byte("pick_n") == 3 and sess.box_up(), 300)
    is_open(sess)
    sess.press("up")
    assert sess.byte("pick_sel") == 2, "up did not wrap around"
    is_open(sess)
    golden("bar-up-no-background", sess.image(), core)


# A face takes `LeftMargin + FaceSize + RightFaceMargin`, 72 pixels, off the
# bar —`Window_Message::UpdateCursorRect`—: with the face on the left the
# bar starts past it, at the text area's 2 + 72, and with it on the right
# it stops at 2 + 236 - 72, short of the face. The window is at the bottom,
# so its text area starts at the screen's (8, 224 - 80 + 8). `UNDER_FACE`
# is the screen's columns of the first line where the bar must not be,
# with each side.
TEXT_X, TEXT_Y = 8, 224 - 80 + 8
UNDER_FACE = (
    ("bar-face-left", 1, range(TEXT_X, TEXT_X + 2 + 72)),
    ("bar-face-right", 2, range(TEXT_X + 2 + 236 - 72, TEXT_X + 240)),
)


def first_line(image, columns):
    """The first line's pixels in `columns`, its sixteen rows."""
    return [image.getpixel((x, y)) for y in range(TEXT_Y, TEXT_Y + 16)
            for x in columns]


def test_the_bar_leaves_the_face_alone(core):
    """With a face, the bar leaves the face's side alone: the first line's
    pixels there are the same with the bar on it as with the bar gone to
    the second line. Until 2026-11-02 the bar spanned the whole window,
    behind the face —taro saw it in Zounds, in
    `tasks/a-choices-cursor-runs-behind-the-face.md` of
    the-advocate-work—."""
    sess = asking_the_clerk(core, FACES)
    for name, side, columns in UNDER_FACE:
        choice_open(sess)
        assert sess.byte("MSG_FACE_DRAW") == side, (
            "the box draws no face, or not on its side")
        on = sess.image()
        sess.press("down")
        assert sess.byte("pick_sel") == 1, "down did not move the cursor"
        is_open(sess)
        off = sess.image()
        assert first_line(on, columns) == first_line(off, columns), (
            "the bar reaches the face's side of the window")
        golden(name, on, core)
        golden(name + "-second", off, core)
        sess.press("a")
        if side == 1:
            # The next choice comes at once, with the face on the right.
            sess.until("the face on the right",
                       lambda: sess.byte("MSG_FACE_DRAW") == 2, 300)
    sess.until("the clerk done", sess.has_control, 300)
