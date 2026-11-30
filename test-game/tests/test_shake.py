"""`ShakeScreen`: the screen shaking, and back where it was.

The cases, from the tester's "Commands", go to the workshop, map 24, wait
half a second and shake it for a second, waited for:

    shake          strength 3, speed 3, in the middle of the map
    shake-strong   strength 9, speed 8
    shake-edge     strength 3, speed 3, with the camera on the map's top
                   left corner, where the shake shows what is past it
    shake-rain     strength 9, speed 8, in the rain

What is looked at is the screen at the shake's furthest to each side,
`shake_pos`, which is where a wrong offset shows most, and that once it is
over the screen is the map as before, where no rain falls. They came from A Blurred Line's
suite, in the ports, on 2026-11-29, where they were the same four on its
maps 6, 7 and 2.
"""

import pytest

from rm2k_snes_harness import golden

from workshop import arrived, same

CASES = ("shake", "shake-strong", "shake-edge", "shake-rain")


def signed(word):
    return word - 0x10000 if word & 0x8000 else word


@pytest.mark.parametrize("case", CASES)
def test_the_shake_at_its_furthest_each_way(core, case):
    sess = arrived(core, case)
    before = sess.image()
    furthest = {}
    for _ in range(300):
        if sess.has_control():
            break
        sess.advance()
        where = signed(sess.word("shake_pos"))
        side = "right" if where > 0 else "left"
        if where and abs(where) > furthest.get(side, (0, None))[0]:
            furthest[side] = (abs(where), sess.image())
    else:
        raise AssertionError("the shake did not end")
    assert set(furthest) == {"left", "right"}, (
        "the shake went only %s" % sorted(furthest))
    for side, (_, image) in sorted(furthest.items()):
        golden("%s-%s" % (case, side), image, core)
    # The rain's drops fall on: only the dry ones are the map as before.
    if case != "shake-rain":
        sess.run(5)
        assert same(sess.image(), before), "after the shake the screen is not as before"
