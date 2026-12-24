"""A `MovePicture` of more than 255 frames on a small picture: the sundial,
map 522, whose event shows three digits, transparent, and fades them in as
they slide: the 1 for five seconds, the 2 for eight and a half and the 3 for
two; and then another, parallel, shows the 3 again where it got and takes it
back, to where the 1 was shown, for twenty. It shows it again because a page
that moves a number it does not show may move anybody's, and the converter then
leaves out the satchel, whose pieces are never moved.

The ramp's arithmetic is a byte's, so past 255 frames it steps every second
one, as a big picture's does, and what RM2k shows on an even frame is what the
console does: `from + (to - from) * step / steps`. The 3, short, steps every
frame. A move that interrupts a long one goes at its own pace: the 2 is sent
back, in half a second, before it got there. Past 510 frames it steps every
third, and so on: the 3's twenty seconds are 240 steps of five frames, as the
third card of Desert Nightmare's credits, which goes up for as long. One past
2040, every eighth, is still not done, and the converter says so: the 1's
last.

In snes9x and in bsnes. Until 2026-12-19 a move past 255 was not done at all,
and seen red so: the 1 and the 2 stayed where they were shown, transparent.
Vampires Dawn's map 88 fades its sentences in for five seconds. Until
2026-12-23 one past 510 was not, and the 3 seen red so: it stayed where it was.
"""

from rm2k_snes_harness import golden

from play import boot, go_to

STEP = 3031
# The highest number is in slot 0.
ONE, TWO, THREE = 2, 1, 0


def state(sess, slot):
    """Slot `slot`'s corner and its transparency."""
    def word(name):
        return int.from_bytes(
            sess.console.ram(sess._ram(name) + 2 * slot, 2), "little")
    return (word("PIC_X"), word("PIC_Y"),
            sess.console.ram(sess._ram("PIC_TRANS") + slot, 1)[0])


def way(a, b, step, steps):
    """`step` of `steps` of the way, rounded towards where it left."""
    return tuple(p + (abs(q - p) * step // steps) * (1 if q > p else -1)
                 for p, q in zip(a, b))


def test_a_long_move_steps_every_second_frame(core):
    sess = boot(core)
    go_to(sess, "Sundial")

    def at_step(step, limit=900):
        sess.until("step %d" % step, lambda: sess.variable(STEP) == step,
                   limit, seen=True)

    slots = (ONE, TWO, THREE)
    sess.until("the digits shown", lambda: sess.map_() == 522 and all(
        sess.console.ram(sess._ram("PIC_IMG") + s, 1)[0] < 0x80
        for s in slots), 900, seen=True)
    start = {s: state(sess, s) for s in slots}
    at_step(1)
    seen = []
    for _ in range(340):
        seen.append({s: state(sess, s) for s in slots})
        sess.advance()
    # Fifty-six tenths of RM2k's 200 across and 30 down, on our screen.
    goal = {ONE: (start[ONE][0] + 160, start[ONE][1] + 28, 0),
            TWO: (start[TWO][0] + 160, start[TWO][1], 0),
            THREE: (start[THREE][0] + 160, start[THREE][1], 0)}
    # The first frame read is already one of the ramps': how many steps in.
    first = next(k for k in range(1, 9)
                 if way(start[THREE], goal[THREE], k, 120) == seen[0][THREE]
                 and way(start[THREE], goal[THREE], k + 1, 120)
                 == seen[1][THREE]
                 and way(start[THREE], goal[THREE], k + 2, 120)
                 == seen[2][THREE])
    for n, now in enumerate(seen):
        frame = first + n
        for slot, steps, pace in ((THREE, 120, 1), (ONE, 150, 2),
                                  (TWO, 255, 2)):
            step = min(frame // pace, steps)
            assert now[slot] == way(start[slot], goal[slot], step, steps), (
                "slot %d, %d frames in" % (slot, frame))

    at_step(3)
    sess.run(40)
    assert state(sess, TWO) == (start[TWO][0] + 16, start[TWO][1], 0), (
        "half a second after it was sent back")
    at_step(5)
    assert state(sess, ONE) == goal[ONE], "past 2040 frames it is not done"
    # Only now: while any is transparent all three blend at half, whose green
    # the two cores round a step apart.
    golden("long-moves", sess.image(), core)

    at_step(6)
    seen = []
    for _ in range(1215):
        seen.append(state(sess, THREE))
        sess.advance()
    back = start[ONE][:2] + (0,)
    assert seen[-1] == back, "twenty seconds, and it is not there"
    # The first frame read is one of the first step's: which, is not asked.
    assert any(all(now == way(goal[THREE], back, min((first + n) // 5, 240),
                              240) for n, now in enumerate(seen))
               for first in range(5)), "it does not step every fifth frame"
