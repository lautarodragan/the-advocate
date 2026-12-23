"""`TintScreen` at its corners, and `FlashScreen`.

The three tints are the same workshop with another tint, applied at once:
black —every channel at zero—, grey —saturation at zero, the path that
averages the three channels— and one with the channels past 100, where the
arithmetic can overflow. And the lightning, a white flash of the whole
screen for four tenths, waited for: the screen is not the map during it
and is the map again after.

And the same flash over five seconds, which is more frames than a byte counts.

The cases `tint-black`, `tint-grey`, `tint-bright` and `lightning`, from the
tester's "Commands", go to the workshop, map 24, wait half a second and
then tint or flash. They came from A Blurred Line's suite, in the ports, on
2026-11-29, where they were `saturate`, `saturate-grey`,
`saturate-brightness` on its map 73 and `lightning` on its map 1; the last
was seen red there with the old `lda #0`.
"""

import pytest

from rm2k_snes_harness import golden

from workshop import arrived, same, until_tick


@pytest.mark.parametrize("case", ("tint-black", "tint-grey", "tint-bright"))
def test_the_tint_at_its_corners(core, case):
    sess = arrived(core, case)
    before = sess.image()
    sess.until("the page over", sess.has_control, 300)
    sess.run(5)
    assert not same(sess.image(), before), "the screen was not tinted"
    golden(case, sess.image(), core)


def test_the_lightning_whitens_the_screen_and_goes(core):
    sess = arrived(core, "lightning")
    before = sess.image()
    until_tick(sess, 40)
    assert not same(sess.image(), before), "no flash on the screen"
    golden("lightning", sess.image(), core)
    sess.until("the page over", sess.has_control, 300)
    sess.run(5)
    assert same(sess.image(), before), "after the flash the screen is not the map"


def test_a_flash_of_more_than_255_frames_fades_evenly(core):
    """Case `lightning-long`: the same flash over five seconds, 300 frames.
    RM2k's level drops in a straight line, 31 to 0 over them; the ROM divides
    it with a byte, so past 255 it halves what it divides, and drops the
    remainder, which leaves it a quarter of a step over the line. Until
    2026-12-23 a flash this long left its page out, and Vampires Dawn's story
    stopped at one, on its map 140."""
    sess = arrived(core, "lightning-long")
    before = sess.image()
    levels = []
    sess.until("the flash", lambda: sess.word("flash_level"), 60)
    while sess.word("flash_level"):
        levels.append((sess.word("flash_remain"), sess.word("flash_level")))
        sess.advance(draw=False)
    assert levels[0][0] in (299, 300), "the flash starts at %s" % (levels[0],)
    far = [(left, level) for left, level in levels
           if abs(level - 31 * 256 * left / 300) > 128]
    assert not far, "off the line by more than half a step: %s" % far[:5]
    sess.until("the page over", sess.has_control, 300)
    sess.run(5)
    assert same(sess.image(), before), "after the flash the screen is not the map"


def test_a_tint_asked_for_again_every_tick_costs_nothing(core):
    """Case `tint-again`: the workshop tinted at once, and then the same
    tint asked for again on every tick, a `Wait` of 0.0 between them, as
    LISA: The First's map 1 does with a parallel page that is only that
    `TintScreen`. RM2k sets the same tint and nothing changes; here each
    one rebuilt every palette, and the room ran at several frames a tick.
    See tasks/a-tint-asked-for-again-every-frame-costs-three-frames.md."""
    sess = arrived(core, "tint-again")
    before = sess.image()
    # Past the half second the page waits, and the first tint, which is the
    # one that changes the screen and costs its frames.
    until_tick(sess, 45)
    tinted = sess.image()
    assert not same(tinted, before), "the screen was not tinted"
    frames = sess.console.frame_count
    sess.run(60)
    took = sess.console.frame_count - frames
    assert took == 60, "60 ticks of the same tint took %d frames" % took
    assert same(sess.image(), tinted), "the tint changed while asked again"
