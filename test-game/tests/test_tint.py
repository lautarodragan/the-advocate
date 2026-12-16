"""`TintScreen` at its corners, and `FlashScreen`.

The three tints are the same workshop with another tint, applied at once:
black —every channel at zero—, grey —saturation at zero, the path that
averages the three channels— and one with the channels past 100, where the
arithmetic can overflow. And the lightning, a white flash of the whole
screen for four tenths, waited for: the screen is not the map during it
and is the map again after.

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
