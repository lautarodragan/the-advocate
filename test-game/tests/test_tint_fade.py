"""`TintScreen` with a duration fades to its tint, it does not jump.

easyrpg's `Game_Screen::UpdateScreenEffects` takes the current tint
`1 / time_left` of the way to the finish each frame, which after `k` of `N`
frames is `from + (to - from) * k / N`: a straight line, starting on the
frame after the page asks for it. Until 2026-12-04 the ROM set the tint at
once and waited the time out, and every scene that fades to night or to
black jumped.

The case `tint-fade`, from the tester's "Commands", goes to the workshop,
map 24, waits half a second, notes variable 2200 and fades for a second
—sixty frames— to (40, 60, 140, 40) with wait: every channel and the
saturation move, two of them up and two down.

**The ROM moves every other frame** (taro's choice, 2026-12-05): re-tinting
every colour of the map does not fit in one frame on many of A Blurred
Line's maps, so on the odd frames the values jump to the next even step and
the background is tinted, and on the even ones the sprites, and only then
it is uploaded, in that frame's vblank. What is seen is RM2k's line at steps
2, 4, 6…, each on the frame after RM2k computes it, the same as every
frame's; a capture shows the frame drawn before the step's vblank, so the
screen changes between an even frame's capture and the odd one's, and
never the other way: a half-built step never goes up.
"""

from rm2k_snes_harness import golden

from workshop import arrived, same

TARGET = (40, 60, 140, 40)
FRAMES = 60


def tint(sess):
    return (sess.byte("tint_r"), sess.byte("tint_g"), sess.byte("tint_b"),
            sess.byte("tint_s"))


def test_the_tint_fades_over_its_duration(core):
    """The four values walk the line two frames at a time, floored like
    easyrpg's `(int)` of its double —on the odd frames already the next even
    step's— and land on the target on the last one; the screen moves only
    once every two frames; halfway, it is neither the map nor the tinted
    map."""
    sess = arrived(core, "tint-fade")
    before = sess.image()
    sess.until("the tint asked for", lambda: sess.variable(2200), 120)
    assert tint(sess) == (100, 100, 100, 100), (
        "the tint moved on the frame the page asked for it: %s" % (tint(sess),))
    walked = []
    held = []
    shown = before
    for k in range(1, FRAMES + 1):
        sess.advance()
        walked.append(tint(sess))
        image = sess.image()
        if not k % 2 and not same(image, shown):
            held.append(k)
        shown = image
        if k == FRAMES // 2:
            midway = image
    line = [tuple(100 + (to - 100) * (k + k % 2) // FRAMES for to in TARGET)
            for k in range(1, FRAMES + 1)]
    wrong = [(k, got, want) for k, (got, want)
             in enumerate(zip(walked, line), 1) if got != want]
    assert not wrong, "the tint off its line, (frame, ROM, RM2k): %s" % wrong[:4]
    assert not held, "the screen changed on the even frames %s" % held[:4]

    sess.until("the page over", sess.has_control, 300)
    sess.run(5)
    settled = sess.image()
    assert not same(midway, before), "halfway the screen is still the map"
    assert not same(midway, settled), (
        "halfway the screen is already the tinted map: the tint jumped")
    golden("tint-fade-midway", midway, core)
    golden("tint-fade", settled, core)
