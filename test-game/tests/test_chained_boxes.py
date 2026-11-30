"""A map's own text, two boxes in a row: what the cartridge carries of it.

The workshop's Still, map 24, event 2, says two boxes of four lines each
when talked to. A box is found in the cartridge's text block by the
operand of `OP_MESSAGE`, and three things only a map's page shows come out
of this one: the second box's bytes do not start at the block's zero, so an
operand ignored would show the first twice; four lines fill `msg_lines`
whole; and the A that closes the first starts the second at once, with the
page holding the player in between.

The guide's "Workshop" lands the hero in front of the Still, facing him.
It came from A Blurred Line's suite, in the ports, on 2026-11-29, where it
was `text`: the two boxes of its map 255's autostart page.
"""

from rm2k_snes_harness import MESSAGE_SHOWN, golden

from play import boot, go_to

WORKSHOP = 24


def shown(sess):
    """Waits for the box, whole and waiting for a button, and a few ticks
    more for the window to finish opening."""
    sess.until("a box shown",
               lambda: sess.byte("msg_open")
               and sess.byte("msg_state") == MESSAGE_SHOWN
               and not sess.byte("msg_upload"), 300)
    sess.run(30)


def test_two_boxes_of_four_lines_chained(core):
    sess = boot(core)
    go_to(sess, "Workshop")
    sess.until("control on the workshop",
               lambda: sess.map_() == WORKSHOP and sess.has_control(), 300)
    for _ in range(6):
        sess.press("a")
        if sess.running_a_page():
            break
    else:
        raise AssertionError("A in front of the Still started nothing")
    shown(sess)
    golden("workshop-first-box", sess.image(), core)
    sess.advance("a")
    # The second box is composed on the tick the A closes the first, and
    # the page never lets the player go until it is up.
    assert sess.byte("MSG_TYPE"), "the A did not start the second box"
    for _ in range(300):
        assert sess.running_a_page() and not sess.has_control(), (
            "the page let go between the two boxes")
        if sess.box_up():
            break
        sess.advance()
    shown(sess)
    golden("workshop-second-box", sess.image(), core)
    sess.press("a")
    sess.until("the page over", sess.has_control, 300)
