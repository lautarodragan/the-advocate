"""Pictures that take turns in the same tiles of the sprite bank.

**On the slides (map 890)** a projectionist shows three slides over a sign:
the bank has no room for the three at once, and one at a time is what they
are, so each goes up when it is shown —`picture_turns.s`— and the converter
finds them apart from the commands: `together.rs` in rm2k-snes-convert. The
green one is never erased: it stays at transparency 100 under the blue one,
which takes its tiles, and a move brings it back after. In between, the blue
one's number is a big picture's, and the blue one's again. A battle animation
falls beside the first, from the row of blocks after the pictures', and
the menu loads the bank again at the end.

**After a jump (map 891)** a page of the meadow's shows a picture of its own:
it is the map's it is on, whose own picture is another. Until 2026-12-23 it
was looked up in the table of the map the page left.
"""

from rm2k_snes_harness import golden, retro

from arrival import arrived, at
from play import open_the_pause_menu, tap

SLIDES, SIDE_SHOW = 890, 891
AWAY = 0xFFFF

# The projectionist's ticks: a slide comes in 24, stays 36 —the first, with the
# animation, longer—, goes in 24 and leaves 18 or more without any.
RED, RED_AFTER, DARK, GREEN, BLUE = 40, 150, 195, 250, 350
# And then a big picture under the blue one's number, and the blue one again.
BIG, BLUE_AGAIN, BACK = 415, 480, 560


def words(sess, name, n):
    low = sess.console.ram(sess._ram(name), 2 * n)
    return [low[2 * k] | low[2 * k + 1] << 8 for k in range(n)]


def slide(sess):
    """What is drawn where the slides go, at 15 bits."""
    pixels = retro.fifteen_bits(sess.image())
    return [tuple(pixels[y * 256 + x])
            for y in range(28, 120) for x in range(144, 240)]


def hue(pixels):
    """The channel that wins over the slide."""
    totals = [sum(p[c] for p in pixels) for c in range(3)]
    return totals.index(max(totals))


def test_each_slide_is_drawn_in_its_turn(core):
    sess = arrived(core, "picture-turns", SLIDES)
    at(sess, RED)
    red = slide(sess)
    assert hue(red) == 0
    golden("picture-turns-red", sess.image(), core)
    at(sess, RED_AFTER)
    assert slide(sess) == red, "the battle animation went over the slide"
    at(sess, DARK)
    field = slide(sess)
    assert len(set(field)) < len(set(red))
    at(sess, GREEN)
    green = slide(sess)
    assert hue(green) == 1
    golden("picture-turns-green", sess.image(), core)
    at(sess, BLUE)
    blue = slide(sess)
    assert hue(blue) == 2
    golden("picture-turns-blue", sess.image(), core)
    # The green one is up, at 100, and its tiles are the blue one's: of the
    # three slots, numbers 3, 2 and 1, only the last is without.
    assert words(sess, "PICT_LEFT", 3) == [0, 0, AWAY]
    # Its number goes to a big picture, which takes the whole of VRAM, and
    # back to the slide, which goes up again.
    at(sess, BIG)
    assert sess.byte("BIG_FLAGS") & sess.symbol("BIG_ON"), "no big picture"
    at(sess, BLUE_AGAIN)
    assert not sess.byte("BIG_FLAGS") & sess.symbol("BIG_ON")
    assert slide(sess) == blue, "the slide after the big picture is not itself"
    at(sess, BACK)
    assert slide(sess) == green, "the slide a move brings back is not itself"
    # The menu loads the bank again over whatever was up.
    open_the_pause_menu(sess)
    assert slide(sess) != green, "the menu did not open"
    tap(sess, "b")
    sess.until("back on the map", sess.has_control, 300)
    sess.console.run(30)
    assert slide(sess) == green, "the slide did not come back from the menu"


def test_a_picture_after_a_jump_is_the_map_s_it_is_on(core):
    sess = arrived(core, "picture-after-a-jump", SIDE_SHOW)
    at(sess, 10)
    golden("picture-after-a-jump", sess.image(), core)
