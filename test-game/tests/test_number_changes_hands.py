"""A picture's number is one picture's, big or small: the cases
`number-changes-hands` and `number-of-one-left-out`, on the meadow.

In RPG Maker 2000 a `ShowPicture` takes the place of whatever its number
showed. The console has two places: a big picture is BG1 with the map
hidden, and a small one is objects, in a slot. Until 2026-12-23 showing one
did nothing to the other: `Curtain`, RM2k's whole screen, stayed up under
the digit shown with its number, and the digit was not even drawn, since a
big picture covers the small ones of its number or lower. The credits of
Desert Nightmare, map 185, are seven cards under number 2, of which the
third is small: the second stayed up in its place, and the third's
`MovePicture`, which names the number, moved it: see
`tasks/desert-nightmare-a-credits-card-lingers-under-the-one-in-sprites.md`
in the tasks repository.

* The first shows the curtain as picture 1 and then `Digit1`: the meadow is
  back with the digit on it. The curtain again: it is up, and no slot holds
  the digit. Then the drape as picture 2, over it, and the digit as 1, under
  the drape: the curtain, which the console remembers under the drape, is
  not what comes back when the drape goes, but the meadow and the digit.
* The second shows the curtain and then, with its number, a digit that
  rotates, which the console does not show and the compiler leaves out: the
  curtain goes all the same, and the meadow is seen.

Both seen red with the tools before the change, on both cores: the curtain
was still up one second after the digit was shown.
"""

from play import playing
from test_big_under import CURTAIN, DRAPE, meadow, share, shown
from test_small_over_big import AROUND, DIGIT1, SETTLE

STEP = 120


def corner(sess):
    """What the screen has where the digit goes."""
    x, y = DIGIT1
    return sess.image().convert("RGB").crop(
        (x - AROUND, y - AROUND, x + AROUND, y + AROUND)).tobytes()


def slots(sess):
    """The images the small pictures' slots hold."""
    held = sess.console.ram(sess._ram("PIC_IMG"), sess.symbol("PIC_SLOTS"))
    return [image for image in held if image != sess.symbol("PIC_NONE")]


def test_a_number_is_one_picture_s_big_or_small(core):
    sess = playing(core, "number-changes-hands", seen=True)
    shown(sess, "the curtain, picture 1", CURTAIN)
    meadow(sess, "the meadow, with the digit shown as picture 1")
    for _ in range(SETTLE):
        sess.advance()
    with_digit = corner(sess)
    assert len(slots(sess)) == 1
    shown(sess, "the curtain again, in the digit's place", CURTAIN)
    assert slots(sess) == [], (
        "the digit still has its slot, with the curtain up under its number")
    shown(sess, "the drape, picture 2, over the curtain", DRAPE)
    # The digit is shown now, under the drape, in the curtain's place.
    sess.until("the digit in its slot", lambda: slots(sess), STEP, seen=True)
    assert share(sess, DRAPE) > 0.9
    meadow(sess, "the meadow and not the curtain, with the drape erased")
    for _ in range(SETTLE):
        sess.advance()
    assert corner(sess) == with_digit, "the digit is not on the meadow"
    sess.until("the case over", sess.has_control, 600, seen=True)
    for _ in range(SETTLE):
        sess.advance()
    assert slots(sess) == []
    assert corner(sess) != with_digit, (
        "there was no digit on the meadow: it is the same without it")


def test_one_left_out_takes_down_the_one_of_its_number(core):
    sess = playing(core, "number-of-one-left-out", seen=True)
    shown(sess, "the curtain, picture 1", CURTAIN)
    meadow(sess, "the meadow, with picture 1 shown again as one left out")
    assert not sess.has_control(), "the case erased it, not the ShowPicture"
    sess.until("the case over", sess.has_control, 600, seen=True)
