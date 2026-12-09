"""A place title the sprite bank has no room for borrows the cache's slots
while it shows: the pageant, map 74.

The pageant is the throng —map 73, `test_throng.py`— with one event more:
a parallel page that fades a 256x40 banner in on arrival where Vampires
Dawn shows its place titles, holds it four seconds, fades it out and erases
it, as Vampires Dawn's Shannar, Klennar or ice forest do. The banner goes as
a band of BG2 —`test_band.py`—, whose cells are tiles of the sprite bank,
and the throng's bank is full: its cache already has fewer slots than
onlookers on screen, so taking the banner's tiles for good would make more
of them wait the whole time. Since 2026-12-08 (taro's (b), in the task
`a-title-the-vram-cannot-hold-is-not-drawn`) the banner borrows the cache's
last slots while it is up —`pictures::lend` in the converter, `lend_take`
in the runtime's band.s—: the cache counts that many fewer, the furthest
onlookers wait for one, and the banner's tiles go up into those slots; when
it is erased the cache has them back.

Looked at on both cores: the band up over the layer above, the cache
lowered by the slots lent while it is up and the doorkeeper, a cell from the
hero, still drawn; then, the banner erased, the cache whole again. And a
golden of the banner over the throng.

Seen red with the tools before the change: the banner was not drawn at all
—"aren't drawn here" in the converter's log— and the band never came up.
"""

from rm2k_snes_harness import golden

from arrival import guided
from test_throng import DOORKEEPER, rows

PAGEANT = 74
# `BAND_KIND` in band.s: what the band's rows on the screen carry.
BK_NONE, BK_LAYER = 0, 2


def kind(sess):
    return sess.byte("BAND_KIND")


def test_a_title_the_bank_has_no_room_for_borrows_the_cache_s_slots(core):
    sess = guided(core, "Pageant", PAGEANT)
    sess.until("the banner up over the layer above",
               lambda: kind(sess) == BK_LAYER, 240)
    lent = sess.byte("LEND_K")
    assert lent > 0, "the banner borrows none of the cache's slots"
    during = sess.byte("CACHE_N")
    for _ in range(4):
        sess.advance()
    drawn = {e for e, (_, shown) in rows(sess).items() if shown}
    assert DOORKEEPER in drawn, "the doorkeeper waits while the banner is up"
    assert len(drawn) <= during, "more onlookers drawn than the cache's slots"
    golden("pageant-banner", sess.image(), core)

    sess.until("the banner erased", lambda: sess.byte("LEND_SLOT") == 0, 600)
    assert sess.byte("CACHE_N") == during + lent, "the cache has its slots back"
    sess.until("the band off", lambda: kind(sess) == BK_NONE, 60)
