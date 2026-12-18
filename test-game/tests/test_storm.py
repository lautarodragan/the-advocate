"""A band in the window's palette beside a box, on every frame: the storm,
map 76, on the `test-storm` cartridge.

The storm is the garden —map 2— with three parallel events: one fades the
256x40 banner in on arrival where Vampires Dawn shows its place titles and
erases it five seconds later; another, a second and a half in, opens a box
at the bottom with a face and a name in colour 2, which stays up; and a third flashes the screen every few seconds with a tint
that goes up in a tenth and back in a second, as Vampires Dawn's Klennar
does with its lightning. The garden's cells leave the band only palette
0, the window's, so channel 5 writes the band's colours above the band
and the window's back below it: see "palette 0 beside a window" in the
runtime's band.s.

`test_procession.py` asks the band to stay up beside the box, on a few
ticks. This asks for **every frame** to be right, because what broke
Klennar's title (2026-12-09,
`tasks/vampires-dawn-klennar-s-title-and-the-box-swap-palettes.md` in the
tasks repository) showed on one frame in two, and on the box's first two:

* on every frame with the band up, the banner's pixels are those of the
  golden of the band beside the box —its first version wrote them from
  the vblank, and each tint fade's half that ran the vblank out drew the
  title in the window's colours—;
* on every frame with the box open, the window's background is that
  golden's —the box opened in the banner's colours, with the face dark,
  when the opening's vblank ran out before channel 5 was set—;
* and with the banner erased, the window's lines are those of the golden
  of the box alone —the band going took the box's ink off, and the name in
  colour 2 came out black—.

With the probe's `VBLANK_STALL` holding `flush_video` until each of
`STALLS` once the band is up, so that the band's and the window's vblank
work lands as late as on Klennar, where the tint's halves and the poses
fill the vblank. On snes9x and bsnes.
"""

import os

import pytest
from PIL import Image

from rm2k_snes_harness import MESSAGE_SHOWN, Session, current, golden, retro

PROBE = "test-storm"
STORM = 76
# `BAND_KIND` in band.s.
BK_NONE, BK_LAYER = 0, 2
WIDTH = 256
# The bottom window's lines, `PLACE_BOTTOM` on, down to the arrow of a box
# that waits for a key, which blinks.
WINDOW = range(144, 208)
# No stall, and stalls that land the band's and the window's vblank work
# past the vblank's end. 260: every vblank's work runs into line 0, where
# the HDMA reads channel 5's address, so it is only right if nothing but
# `share_vblank` points channel 5 while the band has it —the face's table
# went there from the forced blank's vblanks, and the box came out in the
# banner's colours for good; at 258 that showed on bsnes one run in a few,
# on the frame the face went up (2026-12-11)—.
STALLS = [0, 248, 254, 258, 260]
# Frames after the banner is erased: past the storm's next flash.
AFTER = 300
BESIDE = "storm-the-banner-beside-the-box"
ALONE = "storm-the-box-after-the-banner"


def neutral(sess):
    """No tint on the screen, nor one under way."""
    level = sess.symbol("TINT_NEUTRAL")
    return (all(sess.byte(n) == level
                for n in ("tint_r", "tint_g", "tint_b", "tint_s"))
            and sess.word("tint_fade_left") == 0)


def frozen(name):
    path = os.path.join(current().goldens, "%s.png" % name)
    assert os.path.exists(path), "%r has no golden yet" % name
    return list(retro.fifteen_bits(Image.open(path)))


def at(pixels, y, x):
    return pixels[y * WIDTH + x]


@pytest.mark.parametrize("stall", STALLS)
def test_the_band_and_the_box_keep_their_colours_on_every_frame(core, stall):
    sess = Session(core, case="storm", on=PROBE)
    sess.until("on the storm", lambda: sess.map_() == STORM, 600)
    sess.until("the fade over", lambda: not sess.byte("fade"), 600)
    sess.until("the banner up", lambda: sess.byte("BAND_KIND") == BK_LAYER,
               240)
    assert sess.byte("BAND_PAL") == 0, "the band in the window's palette"
    top = sess.byte("BAND_TOP") * 8
    band = range(top, top + sess.byte("BAND_ROWS") * 8)
    sess.put_word("VBLANK_STALL", stall)

    # Frame by frame from here: the box opens beside the band, the storm
    # flashes, the band is erased, and the storm flashes again. Each golden
    # is taken eight frames into a stretch with no tint and the box typed.
    seen = []
    erased = None
    due, shots = {}, {}
    for frame in range(1200):
        sess.console.run(1)
        image = sess.console.image()
        kind, open_ = sess.byte("BAND_KIND"), sess.byte("msg_open")
        seen.append((frame, kind, open_, image))
        calm = (neutral(sess) and open_ and not sess.byte("msg_upload")
                and sess.byte("msg_state") == MESSAGE_SHOWN)
        if erased is None and kind == BK_NONE and not sess.byte("BAND_SLOT"):
            erased = frame
        if calm and erased is None and kind == BK_LAYER:
            due.setdefault(BESIDE, frame + 8)
        if calm and erased is not None and frame > erased + 8:
            due.setdefault(ALONE, frame + 8)
        for name, when in due.items():
            if when == frame:
                shots[name] = image
        if erased is not None and frame >= erased + AFTER:
            break
    assert BESIDE in shots, "never the box up beside the band, untinted"
    assert erased is not None, "the banner was never erased"
    assert ALONE in shots, "never the box alone, untinted"
    if stall == 0:
        for name, shot in shots.items():
            golden(name, shot, core)

    beside, alone = frozen(BESIDE), frozen(ALONE)
    banner = [(y, x) for y in band for x in range(WIDTH)
              if at(beside, y, x) != at(alone, y, x)]
    assert banner, "the goldens show no banner"
    lines = [at(beside, y, x) for y in WINDOW for x in range(WIDTH)]
    ground = max(set(lines), key=lines.count)
    background = [(y, x) for y in WINDOW for x in range(WIDTH)
                  if at(beside, y, x) == ground]

    wrong = {"the banner": [], "the box's background": [],
             "the box after the banner": []}

    def banner_wrong(pixels):
        return any(at(pixels, y, x) != at(beside, y, x) for y, x in banner)

    def background_wrong(pixels):
        return any(at(pixels, y, x) != ground for y, x in background)

    def box_wrong(pixels):
        return any(at(pixels, y, x) != at(alone, y, x)
                   for y in WINDOW for x in range(WIDTH))

    # Every frame is judged, and the same screen once: most are the one
    # before.
    judged = {}

    def judge(question, screen):
        if (question, screen) not in judged:
            judged[question, screen] = question(list(screen))
        return judged[question, screen]

    for frame, kind, open_, image in seen:
        screen = retro.fifteen_bits(image)
        if kind == BK_LAYER and judge(banner_wrong, screen):
            wrong["the banner"].append(frame)
        if open_ and judge(background_wrong, screen):
            wrong["the box's background"].append(frame)
        if frame > erased + 1 and judge(box_wrong, screen):
            wrong["the box after the banner"].append(frame)
    bad = {what: frames for what, frames in wrong.items() if frames}
    assert not bad, "stall %d: wrong on frames %s" % (
        stall, "; ".join("%s: %d of them, from %d" % (what, len(f), f[0])
                         for what, f in bad.items()))
