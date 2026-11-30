"""`ShowPicture`'s options and where a picture survives, on the gallery.

They came from A Blurred Line's `tests/rpgmaker/test_pictures_golden.py`,
in the ports, on 2026-11-29: there they jumped to its map 12 from test
pages and showed that game's pictures, `Fortitude` and `ABLrec`. Here they
are cases of the gallery's director —the converter puts a page's pictures in
the bank of the map it runs on, so they run on the gallery, see `arrival.py`—
and the pictures are ours: `Caption`, an amber plate with a transparent
colour around its corners and in a hole, and `Rec`, a red badge. The
scenes A Blurred Line drew with pictures stay there: they are that game's.

`test_pictures.py` has the six pictures at once and the slides.
"""

import pytest

from rm2k_snes_harness import golden

from arrival import arrived, at

# The gallery, map 30: grass and no character but the hero, so that its
# eight sprite palettes are the pictures'. On the yard its characters take
# seven, and the converter left these pictures out.
GALLERY = 30

# The case and the ticks.
COMMANDS = (
    # Two pictures at once, in two numbers: the caption with its transparent
    # colour and the badge at 50 % zoom. At 90 the caption has already been
    # erased and the badge stays. Seen red in A Blurred Line with both slots
    # on palette 7 —`eor #$07` changed to `lda #$07` in `pic_draw`—.
    ("picture-two", (10, 90)),
    # The tone and the transparency of `MovePicture`: it appears from 100
    # transparency —at 5 it is not seen—, goes to tone (200, 50, 50) in two
    # seconds, and the screen is tinted behind it without tinting it. Seen
    # red without storing the ramp's transparency in `pic_tick`: halfway it
    # was not seen. Halfway is not a golden here —the console's blend of a
    # half transparent picture rounds a step apart in snes9x and bsnes—:
    # `test_the_tone_ramps` asks the ramp.
    ("picture-hue", (5, 140)),
    # By variables: the centre comes from 2404 and 2405, and the second time
    # it ends up half outside on the left —x is negative, and the
    # four-fifths computation rounds down—. Seen red reading the x variable
    # for y too. It moves on tick 32: in A Blurred Line, with its own
    # picture, 30 was already past it.
    ("picture-variable", (5, 40)),
    # With the map: the badge stays in its place on the gallery while the
    # camera pans right and down. Seen red drawing it as if it were the
    # screen's —the `beq still` of `pic_draw` changed to `bra`—.
    ("picture-map", (5, 120)),
)


@pytest.mark.parametrize("name,ticks", COMMANDS,
                         ids=[case[0] for case in COMMANDS])
def test_command(core, name, ticks):
    sess = arrived(core, name, GALLERY)
    for tick in ticks:
        at(sess, tick)
        golden("%s-%d" % (name, tick), sess.image(), core)


def ramp(sess, slot):
    """Where slot `slot`'s ramp is: its step and its steps, zero if none."""
    step = sess.console.ram(sess._ram("PIC_R_STEP") + slot, 1)[0]
    steps = sess.console.ram(sess._ram("PIC_R_STEPS") + slot, 1)[0]
    return step, steps


def test_the_tone_ramps(core):
    """`picture-hue` halfway: the caption, the only picture and so slot 0,
    is on its ramp —two seconds, 120 frames— on tick 40, and done by 140."""
    sess = arrived(core, "picture-hue", GALLERY)
    at(sess, 40)
    step, steps = ramp(sess, 0)
    assert steps == 120 and 0 < step < steps, (
        "on tick 40 the caption's ramp is at %d of %d" % (step, steps))
    at(sess, 140)
    assert ramp(sess, 0)[1] == 0, "the ramp is still going on tick 140"


def test_return_from_the_battle(core):
    """`picture-battle`: both pictures are still there after a fight, with
    their tone. The fight uploads its scene to VRAM and its palettes to
    CGRAM; the pictures' tiles come back with the map's bank, and the
    palettes with `scene_cgram_restore`, from `cgram_shadow`, where
    `pic_palette` leaves them. The fight is the test game's first troop,
    the Avispón, won by pressing A."""
    sess = arrived(core, "picture-battle", GALLERY)
    fought = False
    for frame in range(6000):
        sess.console.hold(*(("a",) if frame % 9 == 0 else ()))
        sess.console.run(1)
        fought = fought or bool(sess.byte("BA_MODE"))
        if fought and sess.map_() == GALLERY and sess.has_control():
            break
    else:
        raise AssertionError("the battle did not end: fought %s" % fought)
    sess.console.hold()
    for _ in range(20):
        sess.advance()
    golden("picture-battle-20", sess.image(), core)


def test_return_from_the_menu(core):
    """`picture-menu`: the pause menu covers the picture —it is another
    scene, as in RM2k— and on closing it, it comes back as it was."""
    sess = arrived(core, "picture-menu", GALLERY)
    at(sess, 10)
    sess.choose("b")
    sess.screen_up()
    sess.console.run(30)
    golden("picture-menu-open", sess.image(), core)
    sess.choose("b")
    sess.until("back on the gallery", sess.has_control, 300)
    sess.console.run(40)
    golden("picture-menu-returns", sess.image(), core)


# The clearing, map 4: no events, and room for a set.
CLEARING = 4


def test_a_common_event_shows_its_set(core):
    """`postcard`: an automatic common event, the Postcard, shows two small
    pictures —`Rec` and a digit— on the clearing, waits half a second and
    takes them down. Not on the gallery: a set goes up only on a map with
    room for it past the map's own pictures, and the gallery's take what it
    would need. A common event compiled without a map shows its
    pictures from the table the cartridge shares, by **sets**, whose tiles
    go up to VRAM when one is shown, past the loaded map's bank: see
    `runtime/picture_common.s`. It is the cartridge's only set, so
    `PICTURE_SETS` is 1 and that code is assembled. Its switch is 1349, the
    last of the yard's and gallery's 1300-1349 —1300 to 1334 the meadow's
    cases already use—."""
    sess = arrived(core, "postcard", CLEARING)
    none = sess.symbol("PIC_NONE")
    sess.until("the set going up", lambda: sess.console.ram(sess._ram("PICC_SET"), 1)[0] != none, 120)
    for _ in range(10):
        sess.advance()
    golden("postcard", sess.image(), core)
    sess.until("the postcard over", lambda: not sess.switch(1349), 200)
    sess.advance()
    assert sess.console.ram(sess._ram("PICC_SET"), 1)[0] in (none, 0), "the set is still marked"
