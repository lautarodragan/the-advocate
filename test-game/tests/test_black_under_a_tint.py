"""RM2k's clear colour under a `TintScreen` that brightens: black, where a
drawn black is not.

RM2k tones what it draws —the panorama, the tiles, the characters— and not
the screen it draws on, so where a map draws nothing it is black under any
tint. One that raises a channel past 100 lifts every colour it reaches, a
drawn black too: that is how the two blacks are told apart. Until
2026-12-17 the console's map had one entry of colour memory for both, and
the tint reached it: LISA: The First's first room sat in navy, and Zounds'
dream in grey under its fog. See
`tasks/a-brightening-tint-lifts-the-black-where-the-map-draws-nothing.md`
and `tasks/a-veil-s-black-takes-a-brightening-tint.md` in the tasks
repository.

The islet, map 190, is seven rows of grass around the hero, three of their
cells with black outlines, in the middle of the ChipSet's empty tile; the
reverie, map 191, is the same under `Haze`, a veil, which its page slides in
for a second and leaves there. The cases `black-under-a-tint` and
`black-under-a-veil`, from the tester's "Commands", take the hero there,
tint at once as LISA does, (60, 60, 130) with saturation 120, then fade for
two seconds to (150, 140, 170), which lifts the three channels, and then
flash white for a second. **The flash does reach the clear colour**: RM2k
draws it as a rectangle over the finished screen.
"""

import pytest

from rm2k_snes_harness import core_name, golden

from play import open_the_pause_menu, playing
from test_tint_fade_saturated import shadow, toned

ISLET, REVERIE = 190, 191
# Where the case is: 1 about to tint, 2 tinted and about to fade, 3 the fade
# over, 4 about to flash, 5 the flash over, 6 back from another map.
STAGE = 2360
AT_ONCE = (60, 60, 130, 120)
FADED, FADE_FRAMES = (150, 140, 170, 100), 120
# The screen from the cell the hero lands on: the first lines, over the
# grass, where nothing is drawn; and the grass.
NOTHING = [(x, y) for y in range(0, 44) for x in range(256)]
GRASS = [(x, y) for y in range(48, 160) for x in range(56, 184)]


def fifteen(image, places):
    """Those pixels of a capture, as fifteen-bit colours."""
    pixels = image.convert("RGB").load()
    return [r >> 3 | g >> 3 << 5 | b >> 3 << 10
            for r, g, b in (pixels[at] for at in places)]


def stage(sess, number, limit=400):
    sess.until("stage %d" % number,
               lambda: sess.variable(STAGE) == number, limit, seen=True)


def on(core, case, map_):
    sess = playing(core, case)
    sess.until("on the map", lambda: sess.map_() == map_
               and not sess.byte("fade"), 600)
    stage(sess, 1)
    return sess


def through_the_fade(sess):
    """The fade, tick by tick: the map's two blacks on every step, the clear
    colour's entry and the drawn one's, which is next to it."""
    base = sess.symbol("CGRAM_BASE")
    for k in range(1, FADE_FRAMES + 1):
        sess.advance()
        if k % 2:
            continue            # the palettes are half built: see
                                # test_tint_fade.py
        tint = [a + (b - a) * k // FADE_FRAMES
                for a, b in zip(AT_ONCE, FADED)]
        clear, drawn = shadow(sess)[base:base + 2]
        assert clear == 0, "step %d, tint %s: the clear colour is %#06x" % (
            k, tint, clear)
        assert drawn == toned(0, tint), (
            "step %d, tint %s: a drawn black is %#06x and not %#06x"
            % (k, tint, drawn, toned(0, tint)))


def test_the_clear_colour_stays_black(core):
    sess = on(core, "black-under-a-tint", ISLET)
    before = sess.image()
    assert set(fifteen(before, NOTHING)) == {0}, "there is something drawn"
    # The outlines of the three cells, and the hero's.
    black = [at for at, c in zip(GRASS, fifteen(before, GRASS)) if c == 0]
    assert len(black) > 60, "the grass has %d black pixels" % len(black)

    def blacks(tint, when):
        now = sess.image()
        seen = set(fifteen(now, NOTHING))
        assert seen == {0}, "%s: the clear colour is seen as %s" % (
            when, sorted(map(hex, seen)))
        seen = set(fifteen(now, black))
        assert seen == {toned(0, tint)}, "%s: a drawn black is seen as %s" % (
            when, sorted(map(hex, seen)))
        return now

    stage(sess, 2)
    golden("black-under-a-tint", blacks(AT_ONCE, "tinted at once"), core)
    through_the_fade(sess)
    stage(sess, 4)
    faded = blacks(FADED, "after the fade")

    # The flash reaches it, level by level, and leaves it black.
    levels = []
    while sess.variable(STAGE) == 4:
        sess.advance()
        seen = set(fifteen(sess.image(), NOTHING))
        assert len(seen) == 1, "the flash drew %s" % sorted(map(hex, seen))
        levels.append(seen.pop())
    greys = [level & 31 for level in levels]
    assert levels == [g * 0x421 for g in greys], "the flash is not white"
    assert max(greys) > 25, "the flash did not reach the clear colour: %s" % greys
    sess.run(5)
    blacks(FADED, "after the flash")

    # And a map's load, and the way back from the pause menu.
    stage(sess, 6, 900)
    sess.until("the map up", lambda: not sess.byte("fade"), 200)
    sess.run(5)
    blacks(FADED, "back from another map")
    sess.until("the page over", sess.has_control, 300)
    open_the_pause_menu(sess)
    sess.press("b")
    sess.until("the menu closed", lambda: not sess.byte("menu_open"), 300)
    sess.run(10)
    blacks(FADED, "back from the menu")
    assert faded.size == before.size


def test_the_black_under_a_veil_stays_black(core):
    """What is seen where the map draws nothing is the veil over black, the
    same under every tint: the veil, a picture, takes none either."""
    sess = on(core, "black-under-a-veil", REVERIE)
    assert sess.byte("VEIL_UP"), "the haze is not up as the map's veil"
    before = fifteen(sess.image(), NOTHING)
    assert len(set(before)) > 4, "there is no haze over the nothing"

    stage(sess, 2)
    now = sess.image()
    off = [(at, hex(a), hex(b)) for at, a, b in
           zip(NOTHING, before, fifteen(now, NOTHING)) if a != b]
    assert not off, "tinted at once, %d pixels of the haze moved: %s" % (
        len(off), off[:4])
    # Each core its own golden, as any veil's: see `test_veil_in_bg3.py`.
    suffix = "" if core_name(core) == "snes9x" else "-" + core_name(core)
    golden("black-under-a-veil" + suffix, now, core)
    through_the_fade(sess)
    stage(sess, 4)
    assert fifteen(sess.image(), NOTHING) == before, "the fade reached it"
