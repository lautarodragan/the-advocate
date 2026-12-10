"""Two boxes in a row keep the window up: only the text changes.

In RM2k the A that closes a box starts the window's close and lets the
foreground interpreter, which runs right after on the same frame, take it
back: a message, a choice or a number the page reaches before the frame
ends opens in the window still up —easyrpg's `close_started_this_frame` in
`Window_Message::GetAllowNextMessage`, and the `SetOpenAnimation(0)` of a
window still visible in `StartMessageProcessing`—. A command that ends the
frame in between, a `Wait`, lets the close go through, and the next box
opens a window again. taro saw ours hide the window and show it again
between every two boxes, on 2026-12-09, playing Vampires Dawn: the task
`two-messages-in-a-row-close-the-box-between-them` in the-advocate-work.

The case `boxes-in-a-row` sets a face and says a box; sets the same face
again and says a second, which keeps the window; waits a tenth of a second
and says a third, which opens it again; sets the same face and asks a
choice, which keeps it; "Stay" says a box, which keeps it too; and last
sets another face and says a box, which closes it and opens it again,
where RM2k would keep it: a face that changes with the window up showed
for some frames in the other's colours, see `msg_keep` in
`runtime/message_place.s`. Each box's golden once it is whole, and the
window looked at on every tick from each A to the next box.

Seen red before the change: the window was off on the ticks after each A.
"""

from rm2k_snes_harness import MESSAGE_SHOWN, golden

from play import playing


def shown(sess):
    """Waits for the next box, whole and waiting for a button, and a few
    ticks more."""
    sess.until("a box shown",
               lambda: sess.byte("msg_open")
               and sess.byte("msg_state") == MESSAGE_SHOWN
               and not sess.byte("msg_upload"), 300)
    sess.run(30)


def to_the_next_box(sess):
    """Ticks until the next box is up and typed whole; whether the window
    went off on any of them."""
    closed = False
    for _ in range(300):
        closed |= not sess.byte("msg_open")
        if sess.box_up() and sess.byte("msg_state") == MESSAGE_SHOWN:
            return closed
        sess.advance()
    raise AssertionError("no box after the A")


def test_two_boxes_in_a_row_keep_the_window_up(core):
    sess = playing(core, "boxes-in-a-row")
    shown(sess)
    golden("row-first", sess.image(), core)

    sess.advance("a")
    assert not to_the_next_box(sess), (
        "the window went off between two boxes in a row")
    shown(sess)
    golden("row-second", sess.image(), core)

    sess.advance("a")
    assert to_the_next_box(sess), (
        "the window stayed up across a Wait, which ends the frame")
    shown(sess)
    golden("row-after-a-wait", sess.image(), core)

    sess.advance("a")
    assert not to_the_next_box(sess), (
        "the window went off between a box and the choice after it")
    sess.until("the choice open",
               lambda: sess.byte("pick_active") == sess.symbol("PICK_CHOICE")
               and sess.box_up(), 300)
    sess.run(30)
    golden("row-choice", sess.image(), core)

    sess.advance("a")                   # "Stay"
    assert not to_the_next_box(sess), (
        "the window went off between the choice and the box of its branch")
    shown(sess)
    golden("row-after-a-choice", sess.image(), core)

    sess.advance("a")
    assert to_the_next_box(sess), (
        "the window stayed up for a box with another face")
    shown(sess)
    golden("row-another-face", sess.image(), core)

    sess.press("a")
    sess.until("the case over", sess.has_control, 300)
