"""The autofire: X held presses and releases A on its own.

It is not RM2k's —see the book's divergence "Autofire of A with X"—, but it
lives in the engine: it is `read_pad`, which is where all the input goes
through. What is looked at is what the game sees, which is `pad_a` and its
previous value: the game does not look at A but at its edge, so each time
`pad_a` turns on is a press.

The rhythm ones read RAM **hardware frame by hardware frame**, not by tick:
the autofire counts turns of `read_pad`, which are frames, and a game tick
can last more than one. They stand on the workshop, map 24, where the case
`autofire-stand` lands the hero with nothing in front; the case `autofire`
lands there too and says five boxes, adding one to variable 2283 after each
one closes, so the variable says how many boxes the player closed.

It came from A Blurred Line's suite, in the ports, on 2026-11-30, where it
ran on its map 5, and `test_cores.py` ran the five boxes in both cores,
which every test here does.
"""

from workshop import arrived

CLOSED = 2283
BOXES = 5
# `AUTOFIRE_FRAMES` of `control.s`: turns on and turns off.
FRAMES = 4


def closed(sess):
    return sess.variable(CLOSED)


def sequence(sess, frames, *buttons):
    """`pad_a` and the rising edges the game sees, frame by frame, with
    `buttons` pressed."""
    sess.console.hold(*buttons)
    on, edges = [], []
    for _ in range(frames):
        sess.console.run(1)
        a, before = sess.byte("pad_a"), sess.byte("pad_a_prev")
        on.append(bool(a))
        edges.append(bool(a and not before))
    return on, edges


def standing(core):
    sess = arrived(core, "autofire-stand")
    sess.until_control()
    sess.run(10)
    return sess


def test_holding_x_closes_consecutive_boxes(core):
    """With X held the five are closed; with A held, only one.

    The A one is the control: without it, a five could mean the ROM closes
    the boxes on its own, or that holding any button repeats. Both are
    pressed with the first box already open: an edge that falls while the
    window is being composed does nothing, and A held from before would
    close none.
    """
    sess = arrived(core, "autofire")
    sess.until("the first box", sess.box_up, 300)
    sess.run(120, holding=("x",))
    assert closed(sess) == BOXES, "with X held it closed %d of %d" % (
        closed(sess), BOXES)

    sess = arrived(core, "autofire")
    sess.until("the first box", sess.box_up, 300)
    sess.run(120, holding=("a",))
    assert closed(sess) == 1, "with A held it closed %d and not 1" % closed(sess)


def test_the_rhythm_is_four_on_and_four_off(core):
    """The first frame with X already presses, and then four and four: eight
    presses in 64 frames, the first on frame 0."""
    sess = standing(core)
    on, edges = sequence(sess, 64, "x")
    expected = ([True] * FRAMES + [False] * FRAMES) * (64 // (2 * FRAMES))
    assert on == expected, "".join("1" if x else "0" for x in on)
    assert [k for k, f in enumerate(edges) if f] == list(
        range(0, 64, 2 * FRAMES))


def test_the_real_a_wins(core):
    """A and X together is holding A: always on, a single press."""
    sess = standing(core)
    on, edges = sequence(sess, 64, "a", "x")
    assert all(on), "".join("1" if x else "0" for x in on)
    assert sum(edges) == 1


def test_releasing_x_neither_leaves_a_stuck_nor_presses_extra(core):
    """X is released at each of the eight phases of the cycle: on the next
    frame `pad_a` is off and there is no further edge. And the next X starts
    again pressing on its first frame, because releasing it resets the
    counter."""
    sess = standing(core)
    for phase in range(2 * FRAMES):
        sequence(sess, 2 * FRAMES + phase, "x")
        on, edges = sequence(sess, 32)
        assert not any(on), "phase %d: %s" % (
            phase, "".join("1" if x else "0" for x in on))
        assert not any(edges), "phase %d: one press too many" % phase
        on, edges = sequence(sess, 1, "x")
        assert edges == [True], "phase %d: the new X did not press at once" % phase
        sequence(sess, 16)


def test_releasing_x_with_a_pressed_does_not_release_a(core):
    """With A really pressed, releasing X leaves A on and without edges, at
    any phase."""
    sess = standing(core)
    for phase in range(2 * FRAMES):
        sequence(sess, 2 * FRAMES + phase, "a", "x")
        on, edges = sequence(sess, 16, "a")
        assert all(on) and not any(edges), "phase %d" % phase
        sequence(sess, 16)


def test_releasing_x_halfway_stops_closing_boxes(core):
    """X is released as soon as it closed the second box, and the count
    stays at two even if two seconds go by."""
    sess = arrived(core, "autofire")
    sess.console.hold("x")
    for _ in range(600):
        sess.console.run(1)
        if closed(sess) == 2:
            break
    assert closed(sess) == 2
    sess.console.hold()
    sess.run(120)
    assert closed(sess) == 2, "without X it kept closing: %d" % closed(sess)
