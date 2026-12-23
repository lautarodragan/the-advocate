"""The frames a game draws around its messages with pictures, which the
converter makes the message window: `message_frames.rs` in the converter,
and `window_system.s`.

The puppet theatre, map 510, from the guide, has one event for each way:

* **the booth**, as Ib does it: a common event sets a blank face, which
  moves the text aside, a transparent window at the bottom, and shows
  `Proscenium`, a box that starts a quarter of the screen in with its own
  fill inside; another puts all of it back. Two boxes in it, a choice, a
  number, the game's own window with the frame down, and the frame again;
* **the playbill**, as Unterwegs in Düsterburg does it: `Valance`, a frame
  with nothing inside, over `Backcloth`, at the middle, fading in and out;
  `Valance` has more colours than the window's palette and more tiles than
  its frame has room for;
* **the cue card**, which looks like one and is not: half as wide, it covers
  36 % of the window, and stays a picture under a bare message —with the
  booth's number, 10—;
* **the curtain**, a big picture with the booth's frame over it;
* **the usher**, who has no frame: the game's own window.

Beside the box the map goes on, and who is on it: the hero stands left of it
on the booth's first box, on the window's lines, and is seen. The tools
before this show the booth's text in a System's window, with the blank face
in it; the playbill's on the map, with no frame; and the curtain's, the
picture gone for the booth's.
"""


from rm2k_snes_harness import BSNES, MESSAGE_SHOWN, SNES9X, golden
from rm2k_snes_harness.retro import fifteen_bits

import pytest

from play import (boot, choose, go_to, open_the_pause_menu, tap,
                  walk_and_talk)

BARE, FRAMED = 0x04, 0x80


def shown(sess, limit=600):
    sess.until("a box up", lambda: sess.byte("msg_open")
               and sess.byte("msg_state") == MESSAGE_SHOWN
               and not sess.byte("msg_upload"), limit)
    sess.run(30)


def at(core, event):
    """In front of the event `event`, facing it: the booth's is where the
    guide leaves the hero, and the others are four cells apart."""
    sess = boot(core)
    go_to(sess, "Puppet theatre")
    sess.until("control in the theatre", sess.has_control, 600)
    walk_to(sess, event)
    return sess


def walk_to(sess, event):
    """Along the row in front of them, rightwards, and talks to it."""
    x = {"booth": 3, "playbill": 8, "cue card": 12, "curtain": 16,
         "usher": 18}[event]
    for _ in range(200):
        if sess.cell()[0] == x:
            break
        sess.advance("right")
    sess.run(20)
    assert sess.cell()[0] == x, sess.cell()
    walk_and_talk(sess, "up")


def test_a_frame_is_the_window(core):
    """The booth: its two boxes, the choice and the number in the frame;
    the System's window with the frame down; and the frame again."""
    sess = at(core, "booth")
    shown(sess)
    assert sess.byte("MSG_PLACE") == FRAMED | 2
    golden("frame-box", sess.image(), core)
    sess.press("a")
    shown(sess)
    sess.press("a")
    sess.until("the choice", lambda: sess.byte("pick_active")
               and sess.box_up(), 600)
    sess.run(30)
    golden("frame-choice", sess.image(), core)
    choose(sess, 1)
    sess.until("the number", lambda: sess.byte("pick_active")
               and sess.box_up(), 600)
    sess.run(30)
    golden("frame-number", sess.image(), core)
    sess.press("a")
    shown(sess)
    # At the top, out of the hero's way: the System's own window moves.
    assert sess.byte("MSG_PLACE") == 0
    assert sess.byte("WINDOW_SHOWN") == sess.byte("WINDOW_SYSTEM")
    golden("frame-down", sess.image(), core)
    sess.press("a")
    shown(sess)
    assert sess.byte("MSG_PLACE") == FRAMED | 2
    golden("frame-again", sess.image(), core)
    sess.press("a")
    sess.until("the booth over", sess.has_control, 300)


def test_a_frame_over_its_fill_at_the_middle(core):
    sess = at(core, "playbill")
    shown(sess)
    assert sess.byte("MSG_PLACE") == FRAMED | 1
    golden("frame-over-its-fill", sess.image(), core)
    sess.press("a")
    sess.until("the playbill over", sess.has_control, 300)


def test_a_box_that_covers_less_stays_a_picture(core):
    sess = at(core, "cue card")
    shown(sess)
    assert sess.byte("MSG_PLACE") == BARE | 2
    assert not sess.byte("MSG_FRAME"), "the cue card is a frame"
    golden("frame-not-one", sess.image(), core)
    sess.press("a")
    sess.until("the cue card over", sess.has_control, 300)


def test_a_frame_over_a_big_picture(core):
    sess = at(core, "curtain")
    shown(sess)
    assert sess.byte("MSG_PLACE") == FRAMED | 2
    assert sess.byte("BIG_FLAGS") & 1, "the curtain is not up"
    golden("frame-over-a-big-picture", sess.image(), core)
    sess.press("a")
    sess.until("the curtain over", sess.has_control, 600)
    sess.run(30)
    golden("frame-after-a-big-picture", sess.image(), core)


@pytest.mark.parametrize("between", ["a big picture", "the menu"])
def test_what_reloads_the_map_after_a_frame_leaves_the_games_window(
        core, between):
    """A box in a frame, something that loads the map again with no box up,
    and a box without a frame: it is the one the game draws with no frame
    before it, tile by tile. Until 2026-12-23 the window's tiles and cells
    stayed the frame's, and the box was typed in them: Ib's hanged man, map
    41, looked at twice."""
    alone = at(core, "usher")
    shown(alone)
    want, place = fifteen_bits(alone.image()), alone.byte("MSG_PLACE")

    if between == "a big picture":
        sess = at(core, "curtain")      # goes with its frame's box closed
        shown(sess)
        sess.press("a")
    else:
        sess = at(core, "playbill")
        shown(sess)
        sess.press("a")
        sess.until("the playbill over", sess.has_control, 300)
        open_the_pause_menu(sess)
        tap(sess, "b")
    sess.until("control again", sess.has_control, 600)
    walk_to(sess, "usher")
    shown(sess)
    assert sess.byte("MSG_PLACE") == place
    assert fifteen_bits(sess.image()) == want


def test_in_both_cores():
    """The frame in snes9x and in bsnes: what hides the hero under it is a
    table in the WRAM, which each one starts with something else."""
    one, other = [], []
    for images, core in ((one, SNES9X), (other, BSNES)):
        sess = at(core, "booth")
        shown(sess)
        images.append(fifteen_bits(sess.image()))
    assert one == other, (
        "snes9x and bsnes draw the frame differently: the ROM reads memory "
        "nobody initialised")
