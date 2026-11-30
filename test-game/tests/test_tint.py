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
