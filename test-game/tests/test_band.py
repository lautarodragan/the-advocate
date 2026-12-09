"""A picture too wide for the objects, as a band of BG2: the case
`picture-band`, on the meadow.

The console draws 34 slivers —8-pixel columns of objects— on a line, and
a title as wide as the screen takes nearly all of them: the characters on
its lines lose theirs. Since 2026-12-08 the converter sends such a picture,
when it can, to a band of BG2 —on its lines BG2 shows rows of the message
window's tilemap that carry its cells over the layer above—, and the
objects keep the line: see `runtime/band.s` and `BAND_SLIVERS` in
`rm2k-snes/convert/src/pictures.rs`.

The case shows a 256x40 banner of block letters, 25 slivers as objects,
where Vampires Dawn shows its place titles —centred at (160, 120), its
corner off the 8-pixel grid both ways— at 100 transparency, and fades it in over a
second, as Vampires Dawn does, and leaves it up: its page jumps over its
own `ErasePicture`, which only keeps the converter from drawing it into
the meadow —the test game's `map_pictures`, for a picture its page never
erases—. Before that it calls a common event with a message, as Vampires Dawn's
titles fade in under whoever is talking in another event: its box, whose
lines miss the band's, and the band, which has a palette of its own,
share the screen —the window's tables are cut around the band—; when the
box closes the band is still there.

Two goldens, in snes9x and in bsnes: the band beside the box, and the
band alone. A band in the window's palette beside a box is the
procession's, `test_procession.py`. A box that takes the band's lines and a
choice still win over it, and the camera moving under a band, which makes
its rows of the cells alone: no case here shows those.

Seen red with the tools before the change: the banner was eight 32x32
objects, and the golden of the band up differed.
"""

from rm2k_snes_harness import golden

from play import playing, talk_to

# `BAND_KIND` in band.s: what the band's rows on the screen carry.
BK_NONE, BK_CELLS, BK_LAYER = 0, 1, 2


def kind(sess):
    return sess.byte("BAND_KIND")


def test_a_title_as_wide_as_the_screen_is_a_band(core):
    sess = playing(core, "picture-band")
    # The common event's box, over the banner faded in: a box at the
    # bottom, beside the band.
    sess.until("the box up", sess.box_up, 300)
    assert sess.byte("BAND_PAL") >= 2, "the band in a palette of its own"
    sess.until("the band up beside the box, over the layer above",
               lambda: kind(sess) == BK_LAYER, 60)
    for _ in range(4):
        sess.advance()
    golden("picture-band-beside-a-box", sess.image(), core)

    sess.press("a")
    sess.until("the case over", sess.has_control, 300)
    for _ in range(4):
        sess.advance()
    assert kind(sess) == BK_LAYER, "the band stays when the box goes"
    golden("picture-band", sess.image(), core)
