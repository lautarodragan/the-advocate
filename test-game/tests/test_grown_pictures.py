"""Pictures that grow, and pictures over 100 %, on the greenhouse (map 80):
the gallery's grass with no character but the hero.

The console zooms no small picture, so one that RM2k grows with a
`MovePicture` is shown at a single size: the one it is seen best at —see
`zooms.rs` in rm2k-snes-events and the book's divergence "Pictures that
grow are shown at one size"—. And a picture over 100 % is enlarged when
converting, as RM2k enlarges it: see `enlarge.rs` in rm2k-snes-images.
Until 2026-12-11 neither was shown: The Way's opening was a white screen
and its title missing.

Each case is a page of the greenhouse's director, chosen on the meadow's
board. The director waits half a second, shows the picture and, when it
is done with it, erases it: the screen after that is the map alone, which
the picture's screen is compared with.
"""

import pytest

from rm2k_snes_harness import golden, retro

from arrival import arrived, at

GREENHOUSE = 80

# `name` —that of its case and of its goldens—, the ticks it is looked at,
# and one where it is gone.
SCENES = (
    # The caption, 160x40, shown at 10 % and grown to 150 % in two seconds,
    # waiting; it rests a second and goes out to 400 % fading in half a
    # second, waiting. Seen best a fifth into that fade, at 200 %, where it
    # fills RM2k's screen across four fifths opaque —better than resting at
    # 150 %—: shown there from the start, and faded out there. Looked at
    # resting: not while it
    # fades: a picture half transparent is mixed by the colour math, and
    # there snes9x lands a step of green off bsnes on some 3,500 pixels
    # —measured on 2026-12-11; likely its 16-bit frame, six bits of green—.
    ("picture-grows", (180,), 400),
    # The gondola, 224x168, at 300 %: 672x504 of RM2k's pixels, past every
    # edge of the screen, a big picture of which only the screen is drawn.
    # Over a screen tinted black, the only place an enlarged big picture
    # goes —`big_anywhere` in rm2k-snes-convert—: the tint goes back when
    # it is erased.
    ("picture-enlarged", (60,), 300),
)


@pytest.mark.parametrize("name,ticks,gone", SCENES, ids=[s[0] for s in SCENES])
def test_scene(core, name, ticks, gone):
    sess = arrived(core, name, GREENHOUSE)
    shown = {}
    for tick in ticks:
        at(sess, tick)
        shown[tick] = sess.image()
    at(sess, gone)
    bare = retro.fifteen_bits(sess.image())
    for tick in ticks:
        distinct = sum(1 for a, b in zip(bare, retro.fifteen_bits(shown[tick]))
                       if a != b)
        # The caption at 200 % is 256x75 of the console's pixels; the
        # gondola covers the screen.
        assert distinct > 5000, (
            "%s at tick %d: the picture is not seen, %d pixels differ from "
            "the map alone" % (name, tick, distinct))
        golden("%s-%d" % (name, tick), shown[tick], core)
