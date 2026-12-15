"""A place title BG2 reaches only first in the sprite bank: the gate, map
110.

The gate is the meadow's grass under the showcase's forty upper tiles, ten
guards of People1 and People2 standing still, and the pageant's banner
—`test_pageant.py`—, which a parallel page fades in on arrival, holds four
seconds and fades out, as Vampires Dawn shows its place titles. The banner
goes as a band of BG2 —`test_band.py`—, whose cells are tiles of the sprite
bank. With 150 tiles above the hero the map takes the "+above" layout,
whose BG2 base moves down: BG2 reaches only the bank's first 256 tiles.
After the guards' eleven blocks the banner's 82 tiles went in at 192 and
ended past 256, as Vampires Dawn's Tranak, map 126, did with its title's
110 at 192. Since 2026-12-15 (taro's 1, in the task
`tranak-shannar-and-the-ice-forest-titles-are-still-not-shown`) Wally puts
it first: at tile 64, the row of blocks after the hero's, and the guards
past the first row after it —`first_if_unreached` in Wally's `map.rs`—.

Looked at on both cores: the band up over the layer above, every guard
drawn —they moved to other blocks, and each is still where its row
points—, and a golden of the banner over the guards.

Seen red with the tools before the change: the converter stopped the
build, "a band's tile 256 of the sprite bank is past BG2's reach in layout
WINDOW_ABOVE".
"""

from rm2k_snes_harness import golden

from arrival import guided
from test_throng import rows

GATE = 110
# The guards, the first ten events by the map's order, from zero.
GUARDS = set(range(10))
# `BAND_KIND` in band.s: what the band's rows on the screen carry.
BK_NONE, BK_LAYER = 0, 2


def kind(sess):
    return sess.byte("BAND_KIND")


def test_a_title_past_bg2_s_reach_goes_first_in_the_bank(core):
    sess = guided(core, "Gate", GATE)
    sess.until("the banner up over the layer above",
               lambda: kind(sess) == BK_LAYER, 240)
    # The fade in is a second: the banner whole.
    for _ in range(70):
        sess.advance()
    assert kind(sess) == BK_LAYER, "the band went before its wait"
    drawn = {e for e, (_, shown) in rows(sess).items() if shown}
    assert GUARDS <= drawn, "guards not drawn: %s" % sorted(GUARDS - drawn)
    golden("gate-banner", sess.image(), core)

    sess.until("the band off", lambda: kind(sess) == BK_NONE, 600)
    drawn = {e for e, (_, shown) in rows(sess).items() if shown}
    assert GUARDS <= drawn, "guards not drawn: %s" % sorted(GUARDS - drawn)
