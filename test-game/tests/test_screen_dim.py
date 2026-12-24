"""A black picture over the whole screen darkens what is under it, and hides
nothing.

`Picture/Blackout` is RM2k's whole screen of black. At transparency `t` RM2k
shows what is under it at `t` per cent of its colours, and until 2026-12-23
the console showed black: a picture that big was drawn in BG1 with the map
hidden, and its transparency darkened it over nothing. Ib asks "Return to
title?" over the map at 20. Now it is not drawn: the palettes of what is under
its number are scaled, `screen_dim.s` in the runtime.

The cases, from the tester's "Commands", set variable 2210 and go to a map,
where a page of an event waits for it: on the meadow, with the rest of the
tester, their commands do not fit in WRAM. They say with variable 2200 where
they are, and wait a second at each:

    dimmed            the workshop, map 24: at 20, with a message without its
                      window over it; at 35 over a tint; and gone, erased or
                      with another picture shown under its number
    dimmed-fade       there too: from 100 to 0 in a second, to 50 and to 100
    dimmed-flash      a screen flash without it and under it at 50
    dimmed-pictures   the shuttle, map 540, with a digit of a lower number and one of
                      a higher; two at once; a big picture under it and
                      over it
    dimmed-veil       the reverie, map 191, whose veil is in BG2
    dimmed-veil-bg3   the haze, map 68, whose veil is in BG3 over a panorama

**What each holds up is the whole screen**, pixel by pixel on the console's
fifteen bits: what the same place shows without it, each channel `c` as
`c * t // 100`. So there are no goldens but one, to be looked at.

Seen red with the tools before the change: black from the first step on.
"""

import pytest

from rm2k_snes_harness import golden

from play import playing
from workshop import arrived

STEP = 2200
# Ticks past a step's variable that its screen is looked at.
SETTLED = 10
# The digits of `dimmed-pictures`, on the console's screen: 16x16 around each
# centre, and a pixel for the scaling.
DIGIT1 = (32 - 9, 37 - 9, 32 + 9, 37 + 9)
DIGIT2 = (41 - 9, 37 - 9, 41 + 9, 37 + 9)
DIGIT3 = (51 - 9, 37 - 9, 51 + 9, 37 + 9)


def screen(sess):
    """The screen, each channel in five bits."""
    image = sess.image().convert("RGB")
    return image.size, [tuple(c >> 3 for c in p) for p in image.get_flattened_data()]


def dark(shown, left):
    """`shown` under a black that leaves `left` per cent of it."""
    size, pixels = shown
    table = [c * left // 100 for c in range(32)]
    return size, [tuple(table[c] for c in p) for p in pixels]


def wrong(got, want, skip=()):
    """The pixels of `got` that are not `want`'s, out of the boxes `skip`."""
    (width, _), got = got
    return [(i % width, i // width) for i, (a, b) in enumerate(zip(got, want[1]))
            if a != b and not any(l <= i % width < r and t <= i // width < b_
                                  for l, t, r, b_ in skip)]


def step(sess, number):
    """The case's step `number`, its screen."""
    sess.until("step %d" % number, lambda: sess.variable(STEP) == number, 900,
               seen=True)
    for _ in range(SETTLED):
        sess.advance()
    return screen(sess)


def same(what, got, want, skip=()):
    off = wrong(got, want, skip)
    assert not off, "%s: %d pixels are not RM2k's, the first at %s" % (
        what, len(off), off[0])


def of(shown, box):
    (width, _), pixels = shown
    left, top, right, bottom = box
    return [pixels[y * width + x] for y in range(top, bottom) for x in range(left, right)]


def test_the_map_is_seen_dark(core):
    sess = arrived(core, "dimmed")
    whole = step(sess, 1)
    sess.until("the message", sess.box_up, 300, seen=True)
    sess.run(60)
    with_text = screen(sess)
    letters = wrong(with_text, dark(whole, 20))
    white = max(max(p) for p in with_text[1])
    assert 40 < len(letters) < 1500 and white == 31, (
        "%d pixels are not the map at 20 %%: only the message's should be, whole"
        % len(letters))
    golden("dimmed", sess.image(), core)
    sess.choose("a")
    same("erased", step(sess, 3), whole)
    tinted = step(sess, 4)
    assert wrong(tinted, whole), "the tint did not go"
    same("at 35 over a tint", step(sess, 5), dark(tinted, 35))
    same("another picture under its number", step(sess, 6), tinted, (DIGIT1,))


def test_it_fades_in_a_straight_line(core):
    """Every other frame, two steps at a time, as a tint does: see
    `test_tint_fade.py`, which counts them the same way."""
    sess = arrived(core, "dimmed-fade")
    whole = step(sess, 1)
    sess.until("the fade", lambda: sess.variable(STEP) == 2, 300, seen=True)
    walked = []
    for _ in range(60):
        sess.advance()
        walked.append(screen(sess))
    off = [k for k, got in enumerate(walked, 1)
           if wrong(got, dark(whole, 100 - 100 * ((k - 1) // 2 * 2) // 60))]
    assert not off, "off RM2k's line on the frames %s" % off[:8]
    same("at 0", step(sess, 4), dark(whole, 0))
    same("back to 50, without waiting", step(sess, 5), dark(whole, 50))
    same("back to 100, up and not seen", step(sess, 6), whole)
    # And with no frame of black in between: the map never left.
    assert not sess.byte("BIG_FLAGS")


def test_a_flash_is_under_it(core):
    """The flash at each of its frames, as RM2k lays it: over the map and
    under the picture. A channel may be one off, since the table of a flash
    toward a darker colour rounds on its own."""
    sess = arrived(core, "dimmed-flash")

    def flash(number):
        sess.until("the flash", lambda: sess.variable(STEP) == number, 600, seen=True)
        shots = []
        for _ in range(60):
            sess.advance()
            shots.append(screen(sess))
        return shots

    bright, under = flash(1), flash(2)
    assert max(max(p) for p in bright[8][1]) > 24, "there is no flash"
    for k, (a, b) in enumerate(zip(bright, under)):
        off = max(abs(x - y) for p, q in zip(dark(a, 50)[1], b[1]) for x, y in zip(p, q))
        assert off <= 1, "frame %d of the flash is %d off RM2k's" % (k, off)


def test_a_picture_is_under_it_or_over_it_by_its_number(core):
    sess = playing(core, "dimmed-pictures", seen=True)
    whole = step(sess, 1)
    # Under two, at 50 and at 40, it is at 20.
    for number, left in ((2, 50), (3, 0), (4, 20), (5, 40)):
        got = step(sess, number)
        want = dark(whole, left)
        same("the map and picture 1 at %d %%" % left, got, want, (DIGIT3,))
        # Picture 3 is over picture 2 and under 4, whose 40 darkens it.
        over = whole if number < 4 else dark(whole, 40)
        mine = [(p, w, o) for p, w, o in zip(of(got, DIGIT3), of(want, DIGIT3),
                                             of(over, DIGIT3))]
        assert all(p in (w, o) for p, w, o in mine), "picture 3 is in other colours"
        if number < 5:
            assert sum(p != w for p, w, _ in mine) > 20, (
                "step %d: picture 3 is as dark as what is under picture 2" % number)

    curtain = step(sess, 6)
    assert len(set(curtain[1])) == 1, "the curtain does not cover the screen"
    same("a big picture under it", step(sess, 7), dark(curtain, 50))
    plain = step(sess, 9 - 1)
    lit = step(sess, 9)
    same("the map, with the curtain erased from under it", plain, dark(lit, 50))
    same("a big picture over it", step(sess, 10), curtain)
    same("the map, with the curtain erased from over it", step(sess, 11), dark(lit, 50))
    small = step(sess, 12)
    same("the map, with a digit shown in the black's place", small, lit, (DIGIT2,))
    assert of(small, DIGIT2) != of(lit, DIGIT2), "picture 2 is not the digit"
    sess.until("the case over", sess.has_control, 600)


@pytest.mark.parametrize("name", ("dimmed-veil", "dimmed-veil-bg3"))
def test_a_veil_is_darkened_with_its_map(core, name):
    sess = playing(core, name, seen=True)
    whole = step(sess, 1)
    assert sess.byte("VEIL_SEEN"), "the map's veil is not up"
    got = step(sess, 2)
    if name == "dimmed-veil":
        # The two halves are darkened apart and added after.
        off = max(abs(x - y) for p, q in zip(got[1], dark(whole, 40)[1])
                  for x, y in zip(p, q))
        assert off <= 1, "%d off RM2k's" % off
    else:
        # This one drifts, over a panorama that does: by how much of it is lit.
        before, after = (sum(map(sum, shown[1])) for shown in (whole, got))
        assert 0.34 < after / before < 0.42, "%.2f of the light" % (after / before)
    same("at 0", step(sess, 3), dark(whole, 0))
    sess.until("the case over", sess.has_control, 600)
