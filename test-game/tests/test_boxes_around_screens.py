"""The first box after a battle, a shop, the save menu and the name screen
opens empty, as a box that opens after a `Wait` does.

RM2k closes the window when another scene opens, and the box after it opens
a window again. Ours took the box before's claim on the window —`msg_held`,
which lets a box asked for on the tick that closed the one before keep the
window up— through the screen: no tick runs inside one, so the claim was
still there on the way back. The window came up at once, over whatever its
tiles held, while its four lines were blanked one a frame: after a battle,
the scene's drawings, red and white noise for three frames in A Blurred Line
(2026-12-22, task
`the-first-box-after-a-battle-shows-three-frames-of-garbage` in
the-advocate-work); after the others, the text of the box before.

The case `boxes-around-screens` says an empty box, whose window is the
blank, and then a box before each screen and another after it, with no
command in between that ends the frame. **Every frame** from the screen's
close to the box typed whole is looked at: the window's first one is the
blank, and in the ones after it each pixel of its text area is the blank's
or the finished box's.

Seen red before the change on the four screens and on both cores.

What it does not cover: a big picture that comes or goes between two
boxes, which keeps the window up, as in RM2k; and a custom menu a page
opens, which goes through the same `scene_over`.
"""

import pytest

from rm2k_snes_harness import MESSAGE_SHOWN, name_screen, retro

from battle import Fight
from play import playing, screen_opened, tap

WIDTH = 256
# `place_rows` in runtime/message_place.s, by `MSG_PLACE`'s low bits.
PLACES = [0, 72, 144]
FRAMES = 900


def whole(sess):
    return (sess.box_up() and sess.byte("msg_state") == MESSAGE_SHOWN
            and not sess.byte("msg_upload"))


def shown(sess):
    sess.until("a box shown", lambda: whole(sess), 600)
    sess.run(10)


def window(sess):
    """The window's pixels at 15 bits: its frame's top edge, and its text."""
    pixels = retro.fifteen_bits(sess.image())
    top = PLACES[sess.byte("MSG_PLACE") & 3]
    edge = [pixels[y * WIDTH + x]
            for y in range(top, top + 8) for x in range(WIDTH)]
    text = [pixels[y * WIDTH + x]
            for y in range(top + 8, top + 72) for x in range(8, WIDTH - 8)]
    return edge, text


def win(sess):
    f = Fight(sess)
    f.wait("COMMAND")
    f.play_out()
    for _ in range(200):
        if not f.is_open():
            return
        f.play_frames()
    raise AssertionError("the battle did not close")


def leave(sess):
    """B until the shop or the save menu closes."""
    for _ in range(20):
        tap(sess, "b")
        if not sess.byte("menu_open"):
            return
    raise AssertionError("B did not close the screen")


def give_the_name(sess):
    name_screen.opened(sess)
    name_screen.done(sess)


SCREENS = [("the battle", win), ("the shop", leave), ("the save menu", leave),
           ("the name screen", give_the_name)]


def into_the_screen(sess):
    """A on the box, in frames: the screen's have no ticks."""
    sess.console.hold("a")
    sess.console.run(4)
    sess.console.hold()
    assert screen_opened(sess, 600), "A on the box opened no screen"


def opening(sess):
    """Each frame from here to the box typed whole: its window's text."""
    seen = []
    for _ in range(FRAMES):
        seen.append(window(sess))
        if whole(sess):
            return seen
        sess.console.run(1)
    raise AssertionError("no box %d frames after the screen" % FRAMES)


def test_a_box_after_a_screen_opens_empty(core):
    sess = playing(core, "boxes-around-screens")
    shown(sess)
    edge, blank = window(sess)
    sess.press("a")
    wrong = []
    for name, close in SCREENS:
        shown(sess)
        into_the_screen(sess)
        close(sess)
        frames = opening(sess)
        shown(sess)
        _, after = window(sess)
        up = [k for k, (e, _) in enumerate(frames) if e == edge]
        assert up, "after %s no frame has the window" % name
        if frames[up[0]][1] != blank:
            wrong.append("after %s the window opened with something in it"
                         % name)
        dirty = [k - up[0] for k in up
                 if any(p != b and p != a for p, b, a
                        in zip(frames[k][1], blank, after))]
        if dirty:
            wrong.append("after %s, frames %s of the window show what is not "
                         "the box's" % (name, dirty))
    assert not wrong, "; ".join(wrong)
