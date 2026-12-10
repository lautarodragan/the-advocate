"""A band in the window's palette stays up beside a message box: the
procession, map 75.

The procession is the garden —map 2— with two events more, both parallel:
one fades the 256x40 banner in on arrival where Vampires Dawn shows its
place titles, holds it eight seconds, fades it out and erases it; the
other, a second and a bit in, says two boxes at the bottom, the first with a
face and the second without. In two events because the converter keeps a
picture its own list talks over out of a band. The garden's
cells take every background palette under the layer above's, so the
converter gives the band palette 0, the window's —`band_palette` in the
converter's pictures.rs—. Vampires Dawn's Klennar is the same: its title
fades in while Valnar says "What a lousy weather !" with his face.

The band's lines, 96 to 127, miss the window's, 144 to 223, but until
2026-12-09 a band in palette 0 could not share the screen with a window:
the box took the band off, and the title came back for the end of its fade
out alone —38 frames, in taro's report
(`tasks/vampires-dawn-klennar-s-title-shows-for-38-frames.md` in the tasks
repository)—. Now channel 5 writes the band's colours into palette 0 on
the fifteen lines above the band and the window's back on the fifteen
below it, and the face's colours on the window's lines, as it does for a
face alone: see "palette 0 beside a window" in the runtime's band.s. That
every frame is right, through a storm's flashes and a vblank that runs
out, is `test_storm.py`'s.

Looked at on both cores: the band up over the layer above while each box
is up, with a golden of each, and gone once the page erases it.
"""

from rm2k_snes_harness import golden

from arrival import guided

PROCESSION = 75
# `BAND_KIND` in band.s: what the band's rows on the screen carry.
BK_NONE, BK_LAYER = 0, 2


def kind(sess):
    return sess.byte("BAND_KIND")


def beside_the_box(sess, name, core):
    """The box typed whole, the band up beside it on every tick of a few,
    and the screen's golden."""
    sess.until("the box up", sess.box_up, 600)
    sess.until("the band up beside the box, over the layer above",
               lambda: kind(sess) == BK_LAYER, 60)
    for _ in range(8):
        sess.advance()
        assert kind(sess) == BK_LAYER, "the band went with the box up"
    golden(name, sess.image(), core)


def test_a_band_in_the_window_s_palette_stays_beside_a_box(core):
    sess = guided(core, "Procession", PROCESSION)
    sess.until("the banner up", lambda: kind(sess) == BK_LAYER, 240)
    assert sess.byte("BAND_PAL") == 0, "the band in the window's palette"

    beside_the_box(sess, "procession-beside-a-face", core)
    sess.press("a")
    beside_the_box(sess, "procession-beside-a-box", core)
    sess.press("a")

    sess.until("the banner erased", lambda: sess.byte("BAND_SLOT") == 0, 900)
    sess.until("the band off", lambda: kind(sess) == BK_NONE, 60)
