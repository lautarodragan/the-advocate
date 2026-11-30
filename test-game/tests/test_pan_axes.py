"""Two `PanScreen` moves in a row, the first without a wait: one movement.

RM2k keeps **a finish per axis** —`pan_finish_x` and `pan_finish_y` in
easyrpg's `Game_Player::StartPan`—, and a pan moves one of them from where
the previous one left it. `UpdatePan` then walks the camera toward both at
once, each axis at most the last pan's step a frame, so an up without a wait
followed by a right is a diagonal that ends when its longer leg does, and two
on the same axis are one longer pan at the second one's speed. The page that
waits, waits for what is left: `GetPanWait`.

The camera is read every tick and compared with that model, pixel by pixel:
a golden would see the end, not the way there. Until 2026-11-20 a pan
without a wait waited anyway —`iny` left the flag the `beq` looked at, see
`op_pan` in `interpreter_camera_and_tint.s`—, and the two moves came one
after the other: Zounds' map 97 panned up and then right.

And the pan moves **the screen**, which the map's edge stops: `UpdatePan`
advances it only by what `Game_Map::AddScreenX` let the screen move, so a
camera stuck to an edge leaves it on the pan's first frame. Until the same
day the console added the pan to the hero and clamped the sum, and with
the hero by the bottom edge an up pan was spent below the map before the
camera moved: Frozen World's intro, on map 10, panned left for four
seconds before it began to go up. See `pan_at_edge` in `camera.s`.

The cases are the yard's director's pages. They came from A Blurred Line's
`tests/rpgmaker/test_pan_axes.py`, in the ports, on 2026-11-30, where they
were test pages on its map 6.
"""

from arrival import arrived

# RM2k's units: a cell is 256 sixteenths of a pixel.
CELL = 256


def model(pans):
    """The camera's offset from where it started, in whole pixels, after each
    frame, for `pans` issued in the same frame: (dx cells, dy cells, speed).
    It is `StartPan` and `UpdatePan`, without the map's edges."""
    finish = [0, 0]
    for dx, dy, speed in pans:
        finish[0] += dx * CELL
        finish[1] += dy * CELL
    step = 2 << max(1, min(6, pans[-1][2]))
    current = [0, 0]
    out = []
    while current != finish:
        for axis in (0, 1):
            left = finish[axis] - current[axis]
            move = min(step, abs(left))
            current[axis] += move if left >= 0 else -move
        out.append((current[0] // 16, current[1] // 16))
    return out


def signed(word):
    return word - 0x10000 if word & 0x8000 else word


def trajectory(sess, ticks):
    """The camera's offset each tick from where it was before the pan, and
    the tint's `tint_b` with it: the tint is the command after the one that
    waits.

    Where the camera was before it is the only thing taken from the pan's
    own count —`pan_px`, what `follow_camera` adds—: the rest is the
    camera, tick by tick. The director waits a second before panning, so
    the pan starts after the arrival's fade, with the camera still."""
    x0 = sess.word("camera_x") - signed(sess.word("pan_px"))
    y0 = sess.word("camera_y") - signed(sess.word("pan_py"))
    seen = []
    for _ in range(ticks):
        seen.append((sess.word("camera_x") - x0, sess.word("camera_y") - y0,
                     sess.byte("tint_b")))
        sess.run(1)
    return seen


def check(core, case, pans):
    # Frame 0 is before the pan: `model` starts after the first one.
    expected = [(0, 0)] + model(pans)
    seen = trajectory(arrived(core, case), len(expected) + 100)
    # The director's second of waiting: the frames before the pan's first
    # are dropped, all but the last, which is frame 0.
    while len(seen) > 1 and seen[1][:2] == (0, 0) and seen[1][2] == seen[0][2]:
        seen.pop(0)
    path = [s[:2] for s in seen]
    assert path[0] in expected, (
        "%s: the camera starts at %s from where it was, which no frame of "
        "RM2k's pan passes through" % (case, path[0]))
    walked = expected.index(path[0])
    for i, at in enumerate(path):
        frame = min(walked + i, len(expected) - 1)
        assert at == expected[frame], (
            "%s: on frame %d of the pan the camera is %s from where it "
            "started, and RM2k's model says %s; frames %d on: %s"
            % (case, frame, at, expected[frame], walked, path[:8]))
    # How many frames after the camera's last one the tint lands: the
    # command after the one that waits.
    tint = walked + next(i for i, s in enumerate(seen) if s[2] != seen[0][2])
    return tint - (len(expected) - 1)


def check_waits_like_one_pan(core, case, pans):
    """The page waits for the longer leg —what is left, `GetPanWait`— and
    goes on as a single pan of that length does: the same frames after the
    camera's last one as the `pan-up` case, which waits on one pan alone and
    whose goldens pin when its tint lands. Whether that lag is RM2k's is
    theirs to say, not this test's."""
    lag = check(core, case, pans)
    alone = check(core, "pan-up", [(0, -2, 2)])
    assert lag == alone, (
        "%s: the tint lands %d frames after the camera's last one, and after "
        "a single pan it lands %d after" % (case, lag, alone))


def test_an_up_and_a_right_are_a_diagonal(core):
    """Up 2 without a wait and right 3 with one, both at speed 3 —a pixel a
    frame—: both axes move from the first frame, y stops at 32 and x goes on
    to 48. One after the other, x would not move until frame 33."""
    check_waits_like_one_pan(core, "pan-diagonal", [(0, -2, 3), (3, 0, 3)])


def test_two_on_the_same_axis_add_up_at_the_last_speed(core):
    """Up 1 at speed 3 without a wait and up 1 more at speed 5: one pan of
    two cells at 4 px a frame, 8 frames. One after the other it was 16
    frames at one pixel and then 4 at four."""
    check_waits_like_one_pan(core, "pan-adds-up", [(0, -1, 3), (0, -1, 5)])


def test_a_pan_leaves_the_edge_on_its_first_frame(core):
    """The hero on the yard's bottom row: the camera is at the edge, 104 px above
    where it would centre him. Up 2 at speed 3 moves it a pixel a frame from
    the first; spent on the hidden part, it did not move at all."""
    check_waits_like_one_pan(core, "pan-edge", [(0, -2, 3)])
