"""A tint asked for right before a fade to black is not seen until the black.

RM2k's erasing transition does not fade the live screen: `Transition::Init`
captures the screen as it was last drawn —`DisplayUi->CaptureScreen()`, in
easyrpg's `transition.cpp`— and fades that picture to black. So a page that
tints the screen and teleports, or erases it, on the same frame shows the
old colours all the way down, and the new tint only on the way back up. A
Blurred Line does it on its map 45, which leaves the "REC" scene with
`TintScreen (40, 40, 30, 70)` and a `Teleport` right after. Until
2026-12-14 the ROM uploaded the tint in the vblank after the page, which
is the fade's first darker frame, and the scene's sepia jumped to the new
colours as it went dark.

The cases, from the tester's "Commands", go to the workshop, map 24, wait
five frames and tint the screen red —(100, 0, 0) at full saturation, so
that nothing tinted keeps any green or blue— and then on the same frame:

* `tint-then-teleport`: jump to the garden, map 2, with the fade;
* `tint-then-teleport-here`: jump to another cell of the workshop, which
  moves the hero in the black and loads nothing;
* `tint-then-erase`: `EraseScreen` with the fade, wait ten frames and
  `ShowScreen`.

What it looks at is the screen: on the way down every frame still has the
grass's green, and on the way up every frame shown is already red, from
the first one. What it does not look at: a tint fade with a duration
running into a teleport —it is frozen with the rest of the world, as in
RM2k—, nor a battle's start, which fades on its own (`battle_fade.s`).
"""

import pytest

from workshop import arrived


def _greens(image):
    """How many pixels have any green or blue: none, on a screen tinted
    (100, 0, 0)."""
    return sum(1 for r, g, b in image.convert("RGB").get_flattened_data()
               if g or b)


def _black(image):
    return not any(image.convert("L").get_flattened_data())


@pytest.mark.parametrize("case", ("tint-then-teleport",
                                  "tint-then-teleport-here",
                                  "tint-then-erase"))
def test_the_tint_waits_for_the_black(core, case):
    sess = arrived(core, case)
    assert _greens(sess.image()), "the workshop has no green to lose"
    # The page, its wait, the fade down, the black and the fade up, a tick
    # at a time, until the player has control again.
    shots = []
    for _ in range(400):
        sess.advance()
        shots.append(sess.image())
        if len(shots) > 1 and sess.has_control():
            break
    else:
        raise AssertionError("400 ticks and the page did not end")
    blacks = [k for k, shot in enumerate(shots) if _black(shot)]
    assert blacks, "the screen never went black"
    first, last = blacks[0], blacks[-1]
    down = shots[:first]
    up = shots[last + 1:]
    assert up, "the screen did not come back from the black"
    lost = [k for k, shot in enumerate(down) if not _greens(shot)]
    assert not lost, (
        "the new tint showed on the way down, before the black, on ticks %s "
        "of %d: RM2k fades the screen it captured" % (lost, first))
    untinted = [last + 1 + k for k, shot in enumerate(up) if _greens(shot)]
    assert not untinted, (
        "the screen came back without the tint on ticks %s: %d pixels with "
        "green or blue on the first" % (untinted, _greens(up[0]) if untinted
                                        else 0))

