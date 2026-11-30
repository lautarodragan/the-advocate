"""`MessageOptions`: the message window at the top, in the middle and at the
bottom, with its background and without it, moving aside when it would
cover the hero, and what follows it —a choice, a number—.

The reading room, map 21, from the guide. Its notice board, up from where
the guide lands, pins a box at each of the three places with the window
and then scrawls one at each without it, on the bare wood. Its low sign,
down at the map's bottom edge, asks for the bottom and for moving aside:
the hero stands at the bottom of the screen in front of it, so the box
goes to the top, like `Window_Message`'s `GetRealPosition`. And the clerk,
on the left, asked to "follow me", puts a box in the middle without the
window with a choice behind it —the same window, so in the same place and
the same way, as in RM2k— and a box at the top with a number to enter
behind it, which goes in the box's window, on its bottom line.

Until 2026-10-04 the compiler dropped `MessageOptions` and every box came
out at the bottom and with a background, which is what these goldens do
not accept. These were A Blurred Line's `test_message_window_golden.py`,
over made-up pages, until 2026-11-29.
"""

import pytest

from rm2k_snes_harness import MESSAGE_SHOWN, golden

from play import boot, choose, go_to, walk_and_talk

READING_ROOM = "Reading room"
# The clerk's topics: `Map0021.json`'s first `ShowChoice` of event 3.
ARROW, BAR, FACES, FOLLOW = range(4)


def shown(sess, limit=600):
    """Waits for the next box, whole and waiting for a button, and a few
    ticks more so the window has finished opening."""
    sess.until("a message composed",
               lambda: sess.byte("msg_open")
               and sess.byte("msg_state") == MESSAGE_SHOWN
               and not sess.byte("msg_upload"), limit)
    for _ in range(30):
        sess.advance()


def in_the_reading_room(core, direction):
    """Booted, in the reading room, and talking to whoever stands
    `direction` of where the guide lands."""
    sess = boot(core)
    go_to(sess, READING_ROOM)
    sess.until("control in the reading room", sess.has_control, 600)
    walk_and_talk(sess, direction)
    return sess


def asking_the_clerk(core, topic):
    sess = in_the_reading_room(core, "left")
    choose(sess, topic)
    return sess


PLACES = ("window-up", "window-middle", "window-down",
          "window-up-no-background", "window-middle-no-background",
          "window-down-no-background")


def test_the_notice_boards_six_places(core):
    """The board's six boxes, each where its `MessageOptions` put it: with
    the window, then without it, where the letters are left with their
    shadow over the map and what falls under them is seen —in RM2k the
    window without a background covers nothing—."""
    sess = in_the_reading_room(core, "up")
    for name in PLACES:
        shown(sess)
        golden(name, sess.image(), core)
        if name == "window-middle-no-background":
            # What a `MessageOptions` set keeps holding until the next
            # one, and goes in the save, like `SaveSystem`: the console's
            # byte has the place and the flags the page asked for.
            options = sess.byte("FAR_MSG_OPTIONS")
            assert options == 1 | sess.symbol("MSG_BARE"), (
                "FAR_MSG_OPTIONS was left at $%02X" % options)
        sess.press("a")
    sess.until("the board read", sess.has_control, 300)


def test_it_moves_out_of_the_way(core):
    """The low sign asks for the bottom with "move aside if it covers the
    hero", and the hero is at the bottom of the screen: it goes to the
    top."""
    sess = in_the_reading_room(core, "down")
    shown(sess)
    where = sess.byte("MSG_PLACE") & sess.symbol("MSG_WHERE")
    assert where == 0, (
        "the window had to move to the top and was left at %d" % where)
    golden("window-runs", sess.image(), core)


def test_the_choice_follows_it(core):
    """The box in the middle and without a background, A, and the choice in
    the same place and the same way."""
    sess = asking_the_clerk(core, FOLLOW)
    shown(sess)
    golden("window-middle-choose-message", sess.image(), core)
    sess.press("a")
    sess.until("the choice", lambda: sess.byte("pick_active")
               and sess.box_up(), 300)
    for _ in range(30):
        sess.advance()
    golden("window-middle-choose", sess.image(), core)


def test_the_number_follows_it(core):
    """The `InputNumber` goes in the box's window, on its bottom line, so
    at the top too."""
    sess = asking_the_clerk(core, FOLLOW)
    shown(sess)
    sess.press("a")
    choose(sess, 0)
    # The box does not wait for a button: the number is entered in it.
    sess.until("the number's box", lambda: sess.byte("msg_open")
               and sess.byte("msg_state") == MESSAGE_SHOWN
               and not sess.byte("msg_upload"), 600)
    sess.run(120)
    golden("window-up-number", sess.image(), core)
