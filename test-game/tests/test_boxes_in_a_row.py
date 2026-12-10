"""Two boxes in a row keep the window up: only the text changes, and the
face, if it is another.

In RM2k the A that closes a box starts the window's close and lets the
foreground interpreter, which runs right after on the same frame, take it
back: a message, a choice or a number the page reaches before the frame
ends opens in the window still up —easyrpg's `close_started_this_frame` in
`Window_Message::GetAllowNextMessage`, and the `SetOpenAnimation(0)` of a
window still visible in `StartMessageProcessing`—, and `InsertNewPage`
clears it and draws the new face at once. A command that ends the frame in
between, a `Wait`, lets the close go through, and the next box opens a
window again. taro saw ours hide the window and show it again between every
two boxes, on 2026-12-09, playing Vampires Dawn: the task
`two-messages-in-a-row-close-the-box-between-them` in the-advocate-work;
and between two boxes with different faces until 2026-12-10, the task
`a-box-with-another-face-closes-the-window-between`.

The case `boxes-in-a-row` sets a face and says a box; sets the same face
again and says a second, which keeps the window; waits a tenth of a second
and says a third, which opens it again; sets the same face and asks a
choice, which keeps it; "Stay" says a box, which keeps it too; then another
face on the same side, the same face on the other side, no face —an empty
box, the window's background alone—, and a face after none, each keeping
the window. Each box's golden once it is whole, and the window looked at
on every tick from each A to the next box.

**And with another face, frame by frame**, on both cores: the window's top
edge as it was on every frame, and each of the face's six cell rows, on
either side, the box before's or the window's background, until a frame
has the new face whole, with the rest of the face's cells blank; and from
there the new face as it is when the box is whole. Kept up with the face
drawn as a box that opens draws it, three or four frames showed the old face
in the new one's colours and the new in the old's: see `face_swap_begin`
in `runtime/message_face.s`.

Seen red before the change: the window was off on the ticks after each A;
and, with the face, off on the frames after each A.

What it does not cover: a box that goes elsewhere or changes its
background, which still closes the window (`msg_keep` in
`runtime/message_place.s`); a face that changes beside a band of BG2,
which shares the face's channel (`test_storm.py` has the face, not the
change); and the console's timing, which `test_face_sides.py` measures for
the emulators.
"""

from rm2k_snes_harness import MESSAGE_SHOWN, golden, retro

from play import playing

WIDTH = 256
# The window's first line by its place, `MSG_PLACE`'s low bits: top, middle,
# bottom —`place_rows` in runtime/message_place.s—. The hero stands low on
# the meadow, so the box dodges him to the top.
PLACES = [0, 72, 144]
# The frames a face change may take, from the A to the box typed whole.
FRAMES = 600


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


def face_cells(sess, side):
    """The face's six cell rows on `side`, each its pixels' places: the
    window's text area starts a cell in, and the face a row and the side's
    column into it —`MSG_FACE_ROW`, `MSG_FACE_COL_LEFT` and
    `MSG_FACE_COL_RIGHT` from the converter—."""
    column = sess.symbol("MSG_FACE_COL_LEFT" if side == "left"
                         else "MSG_FACE_COL_RIGHT")
    x0 = (sess.symbol("WINDOW_TEXT_COL") + column) * 8
    y0 = window_top(sess) + (sess.symbol("WINDOW_TEXT_ROW")
                       + sess.symbol("MSG_FACE_ROW")) * 8
    return [[(y0 + 8 * r + y) * WIDTH + x0 + x
             for y in range(8) for x in range(48)] for r in range(6)]


def window_top(sess):
    return PLACES[sess.byte("MSG_PLACE") & 3]


def of(pixels, places):
    return [pixels[p] for p in places]


def frames_to_the_next_box(sess):
    """From an A to the next box typed whole, a frame at a time: each
    frame's pixels at 15 bits and whether the window was on."""
    sess.advance("a")
    seen = [(retro.fifteen_bits(sess.image()), sess.byte("msg_open"))]
    sess.console.hold()
    for _ in range(FRAMES):
        sess.console.run(1)
        seen.append((retro.fifteen_bits(sess.image()), sess.byte("msg_open")))
        if sess.box_up() and sess.byte("msg_state") == MESSAGE_SHOWN:
            return seen
    raise AssertionError("no box %d frames after the A" % FRAMES)


def face_changes_whole(sess, frames, before, after, blank, side):
    """Every frame keeps the window up, and the face goes from the box
    before's to the next's whole: until the new face is up, each of the
    face's cell rows, on either side, is the box before's or blank; then it
    is up whole, on `side`, with the other side blank; and it stays as it
    is when the box is whole. `side` None: no face after."""
    rows = {s: face_cells(sess, s) for s in ("left", "right")}
    top = window_top(sess)
    edge = [y * WIDTH + x for y in range(top, top + 8) for x in range(WIDTH)]
    up = None
    for k, (pixels, open_) in enumerate(frames):
        window = open_ and of(pixels, edge) == of(before, edge)
        assert window, (
            "frame %d after the A: the window is not up" % k)
        if up is not None:
            same = all(of(pixels, r) == of(after, r) for r in rows[side])
            assert same, (
                "frame %d: the new face changed after it was up" % k)
            continue
        if side is not None and all(of(pixels, r) == of(after, r)
                                    for r in rows[side]):
            up = k
            other = "right" if side == "left" else "left"
            mixed = [n for n, r in enumerate(rows[other])
                     if of(pixels, r) != of(blank, r)]
            assert not mixed, (
                "frame %d: the new face is up and the %s side's rows %s are "
                "not blank" % (k, other, mixed))
            continue
        for s, cells in rows.items():
            for n, r in enumerate(cells):
                kept = of(pixels, r) in (of(before, r), of(blank, r))
                assert kept, (
                    "frame %d: the %s side's face row %d is neither the box "
                    "before's nor blank" % (k, s, n))
    assert side is None or up is not None, "the new face never came up whole"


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

    # The face changes: another on the same side, the same on the other,
    # none, and one after none. The empty box's window is the blank.
    changes = [("row-another-face", "left"), ("row-other-side", "right"),
               ("row-no-face", None), ("row-face-after-none", "left")]
    boxes = [retro.fifteen_bits(sess.image())]
    frames, images = [], []
    for name, side in changes:
        frames.append(frames_to_the_next_box(sess))
        shown(sess)
        images.append(sess.image())
        boxes.append(retro.fifteen_bits(sess.image()))
    blank = boxes[3]
    for k, (name, side) in enumerate(changes):
        face_changes_whole(sess, frames[k], boxes[k], boxes[k + 1], blank,
                           side)
    for (name, _), image in zip(changes, images):
        golden(name, image, core)

    sess.press("a")
    sess.until("the case over", sess.has_control, 300)
