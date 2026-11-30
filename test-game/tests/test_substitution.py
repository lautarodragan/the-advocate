"""`TileSubstitution`: changing one map tile for another, while running.

The parlour's back room, map 47, from the guide: a plank floor in the
middle of the grass and tree crowns above the hero along the top, and a
lever, up from where the guide lands, that asks what to swap. The floor's
planks —plain lower tile 36— go to a stone —72— the room does not have,
and back a few seconds later; the crowns —upper tile 2, above the hero, so
on BG2— go to the top of the big tree —4— one way. Or each for itself.

These tests **do not look at a golden**, and on purpose: a golden freezes
what the ROM drew, so it cannot tell whether a feature was born right. What
is compared is **the same tick of two runs**: one that substitutes and
another that does exactly the same but substitutes a tile for **itself**,
which sets the table and redoes the window just the same without changing
a pixel. So the only difference between the two is what the substitution
draws, and the comparison is at **zero pixels**, like any golden. The
room has nothing that moves or animates, so two runs that chose at
different ticks still draw the same before the lever acts —which the
first assert of each test checks—.

**The inverse gives the screen back** because the stone is drawn nowhere
in the room: `DoSubstitute` changes the values of the translation, not the
keys, so `72 -> 36` sends to 36 **everything** that draws 72 today, which
is only what was planks. The crowns go one way: the way back would also
take whatever else draws the big tree's top.

**And the two runs go one after the other, never at once**: the libretro
core is a single one per process, so two sessions alive at once share the
console and the second runs over the first. That is why `captures` runs a
whole game, keeps the images, and only then starts the other.

These were A Blurred Line's `test_substitution.py`, over its maps 6 and 1
and test pages, until 2026-11-30.
"""

import pytest

from parlour import BACK_ROOM, arrive, talk
from play import choose

# The lever's options.
FLOOR, FLOOR_ITSELF, CROWNS, CROWNS_ITSELF = range(4)
# When the lever's branch does each thing, in ticks after the choice: the
# first `Wait` is of 10 tenths and the second of 30, that is 60 and 180.
SUBSTITUTES = 60
REVERTS = SUBSTITUTES + 180
# What the window takes to catch up: the screen changes on the frame after
# the substitution —`test_the_whole_screen_changes_on_one_frame`—, and
# that this is enough is what the last assert of the round trip measures.
CAUGHT_UP = 70


def captures(core, option, ticks):
    """The captures of one pull of the lever at those ticks after the
    choice, with **a single** game alive."""
    sess = arrive(core, "Back room")
    assert sess.map_() == BACK_ROOM
    sess.walk_until_blocked("up")
    talk(sess)
    # The lever's box first, then its choice.
    sess.until("the lever's box", sess.box_up, 300)
    sess.press("a")
    choose(sess, option)
    sess.tick = 0
    out = []
    for until in ticks:
        sess.run(until - sess.tick)
        out.append(sess.image().convert("RGB").tobytes())
    return out


def test_the_lower_layer_goes_and_comes_back(core):
    ticks = (SUBSTITUTES - 10, SUBSTITUTES + CAUGHT_UP, REVERTS - 10,
             REVERTS + CAUGHT_UP)
    with_sub = captures(core, FLOOR, ticks)
    without = captures(core, FLOOR_ITSELF, ticks)
    assert with_sub[0] == without[0], (
        "the two runs already draw differently **before** substituting, so "
        "the comparison does not measure the substitution")
    assert with_sub[1] != without[1], (
        "the screen did not change on substituting: the command did not "
        "compile —see the cartridge's converter.log— or the stone is drawn "
        "as the planks")
    assert with_sub[2] != without[2], (
        "the substitution undid itself before anyone reverted it")
    # Two things at once: that the inverse undoes, and that the window's
    # refresh finishes in `CAUGHT_UP` frames.
    assert with_sub[3] == without[3], (
        "the inverse substitution did not leave the screen like the "
        "control's, or the window had not caught up yet at %d ticks"
        % CAUGHT_UP)


def test_the_upper_layer_is_substituted_too(core):
    ticks = (SUBSTITUTES - 10, SUBSTITUTES + CAUGHT_UP)
    with_sub = captures(core, CROWNS, ticks)
    without = captures(core, CROWNS_ITSELF, ticks)
    assert with_sub[0] == without[0], (
        "the two runs already draw differently before substituting")
    assert with_sub[1] != without[1], (
        "substituting on the upper layer did not change the screen")


def differing(one, other):
    """The pixels where two captures differ, by index: three bytes each."""
    return {i // 3 for i in range(0, len(one), 3)
            if one[i:i + 3] != other[i:i + 3]}


@pytest.mark.parametrize("layer", ["lower", "upper"])
def test_the_whole_screen_changes_on_one_frame(core, layer):
    """**The first frame that shows the substitution shows all of it.**

    RM2k redraws its spriteset when a tile is substituted, so the screen
    changes from one frame to the next. Until 2026-11-20 the ROM redid
    the window one column a frame, right to left: taro saw Zounds' spikes
    go down over fifteen frames —see the task
    `a-tile-substitution-sweeps-across-the-screen` in the-advocate-work—.
    Against the control, at the same ticks: the pixels that differ on the
    first tick that differs at all have to be the ones that differ once the
    window has caught up. The background and the upper layer go up apart,
    in different vblanks, so both are asked."""
    option, control = ((FLOOR, FLOOR_ITSELF) if layer == "lower"
                       else (CROWNS, CROWNS_ITSELF))
    ticks = list(range(SUBSTITUTES - 2, SUBSTITUTES + 64))
    ticks.append(SUBSTITUTES + CAUGHT_UP)
    with_sub = captures(core, option, ticks)
    without = captures(core, control, ticks)
    diffs = [differing(a, b) for a, b in zip(with_sub, without)]
    final = diffs[-1]
    assert final, "the substitution did not change the screen"
    first = next(i for i, d in enumerate(diffs) if d)
    assert first > 0, "the runs already differ before substituting"
    missing = final - diffs[first]
    columns = sorted({p % 256 // 8 for p in missing})
    assert not missing, (
        "tick %d shows the substitution in %d of its %d pixels: the columns "
        "of eight %s change later" % (ticks[first], len(final) - len(missing),
                                      len(final), columns))
    assert diffs[first] == final, (
        "tick %d differs from the control in pixels that tick %d does not"
        % (ticks[first], ticks[-1]))
