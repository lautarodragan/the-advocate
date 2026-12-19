"""A `MovePicture` back to the place of its `ShowPicture`, on small pictures:
the shuttle, map 540, whose event shows three digits and sends them away and
back. RM2k takes a picture to the place the move says, wherever an earlier one
left it: a menu's bar slides in and out again.

The 1 gets to the other side and comes back; the 2 is sent back halfway there;
the 3 is only faded in, by a move whose place is its own, and does not stir.
Each step is RM2k's straight line, `from + (to - from) * step / steps`, frame
by frame. Then the two are taken over there at once, and the 1 back at once.

In snes9x and in bsnes. Until 2026-12-19 such a move was compiled with no
place, as if the picture had never left it, and seen red so: the 1 stayed on
the other side and the 2 where the move back found it.
"""

import pytest

from rm2k_snes_harness import golden

from play import boot, go_to

STEP = 3050
# The highest number is in slot 0.
ONE, TWO, THREE = 2, 1, 0
SLOTS = (ONE, TWO, THREE)


def state(sess, slot):
    """Slot `slot`'s corner and its transparency."""
    def word(name):
        return int.from_bytes(
            sess.console.ram(sess._ram(name) + 2 * slot, 2), "little")
    return (word("PIC_X"), word("PIC_Y"),
            sess.console.ram(sess._ram("PIC_TRANS") + slot, 1)[0])


def way(a, b, step, steps):
    """`step` of `steps` of the way, rounded towards where it left."""
    step = min(step, steps)
    return tuple(p + (abs(q - p) * step // steps) * (1 if q > p else -1)
                 for p, q in zip(a, b))


@pytest.fixture
def shuttle(core):
    sess = boot(core)
    go_to(sess, "Shuttle")
    sess.until("the digits shown", lambda: sess.map_() == 540 and all(
        sess.console.ram(sess._ram("PIC_IMG") + s, 1)[0] < 0x80
        for s in SLOTS), 900, seen=True)
    return sess


def at_step(sess, step):
    sess.until("step %d" % step, lambda: sess.variable(STEP) == step,
               900, seen=True)


def watch(sess, frames):
    """The three's states for `frames` frames from this one."""
    seen = []
    for _ in range(frames):
        seen.append({s: state(sess, s) for s in SLOTS})
        sess.advance()
    return seen


def check(seen, ramps):
    """Every frame of `seen` is `ramps`' —slot: from, to, steps—, from the
    one of the first steps its first frame is at."""
    def at(n, frame):
        return all(seen[n][s] == way(a, b, frame, steps)
                   for s, (a, b, steps) in ramps.items())
    first = next((k for k in range(9)
                  if all(at(n, k + n) for n in range(5))), None)
    assert first is not None, "no ramp starts as RM2k's: %r" % seen[:5]
    for n in range(len(seen)):
        assert at(n, first + n), "%d frames in: %r" % (first + n, seen[n])


def test_a_picture_sent_back_goes_back(shuttle, core):
    sess = shuttle
    start = {s: state(sess, s) for s in SLOTS}
    # RM2k's 200 across and 30 down, on our screen.
    far = {ONE: (start[ONE][0] + 160, start[ONE][1] + 28, 0),
           TWO: (start[TWO][0] + 160, start[TWO][1], 0)}
    faded = start[THREE][:2] + (0,)
    at_step(sess, 1)
    check(watch(sess, 50), {ONE: (start[ONE], far[ONE], 30),
                            TWO: (start[TWO], far[TWO], 120),
                            THREE: (start[THREE], faded, 60)})

    at_step(sess, 3)
    back = watch(sess, 75)
    # Where the move back found the 2, which a step or two has left by now.
    assert start[TWO][0] < back[0][TWO][0] < far[TWO][0]
    halfway = next(
        (x for x in range(back[0][TWO][0], far[TWO][0])
         if all(way((x,), start[TWO][:1], 1 + n, 30) == back[n][TWO][:1]
                for n in range(5))), None)
    assert halfway is not None, "the 2 does not go back: %r" % back[:5]
    check(back, {ONE: (far[ONE], start[ONE], 60),
                 TWO: ((halfway,) + start[TWO][1:], start[TWO], 30),
                 THREE: (faded, faded, 1)})
    at_step(sess, 4)
    assert {s: state(sess, s)[:2] for s in SLOTS} == {
        s: start[s][:2] for s in SLOTS}, "they are where they were shown"
    golden("moved-back", sess.image(), core)


def test_a_picture_sent_back_at_once_is_there(shuttle):
    sess = shuttle
    start = {s: state(sess, s) for s in SLOTS}
    at_step(sess, 6)
    assert state(sess, ONE)[0] == start[ONE][0] + 160
    assert state(sess, TWO)[0] == start[TWO][0] + 160
    at_step(sess, 7)
    assert state(sess, ONE) == start[ONE]
    assert state(sess, TWO)[0] == start[TWO][0] + 160, "and only the one"
