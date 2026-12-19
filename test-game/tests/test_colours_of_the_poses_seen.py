"""A character's fifteen colours come from the poses it can be seen in.

A character is an object palette: fifteen colours for the twelve poses of its
block of the CharSet. Who moves has its twelve in the cartridge, and until
2026-12-19 its colours were chosen from the twelve too, also when its pages and
routes only show some: El Dorado's jaguar, whose block holds a frog and a
jellyfish in its other rows, was drawn brown and blue.

The menagerie, map 570, with `CharSet/Menagerie.png`, whose every character has
more than fifteen colours in its block and no more in what is seen of it:

* *Fox*'s page fixes its graphic, facing up. A route walks it to the right and
  down, and it goes on showing one pose. The other rows are other animals.
* *Tram* faces right, and its route takes it right and left.
* *Kite* faces down; the Keeper turns it right, and the Bell up. Each of the
  three rows has five colours of its own: all fifteen count.
* *Hatch*'s page fixes its graphic too, facing down, and the Keeper turns it
  right: the face commands reach a fixed page, and open it. Both poses count.

What is seen has to be the CharSet's own colours, to the last pixel.
"""

from PIL import Image

from arrival import guided
from play import INSIST
from test_stepping_by_the_page import drawing

MENAGERIE = 570
FOX, TRAM, KITE, HATCH = DRAWN = 0, 1, 2, 5
UP, RIGHT, DOWN, LEFT = range(4)
MIDDLE = 1
KEEPER_DONE, BELL_DONE = 2840, 2841
RIGHT_COLOURS = dict.fromkeys(DRAWN, 0)


def sheet():
    image = Image.open("CharSet/Menagerie.png")
    return image, image.convert("RGB")


def pose(index, row):
    """The pose's pixels at fifteen bits, `None` for the transparent ones."""
    indexed, colours = sheet()
    x, y = index * 72 + MIDDLE * 24, row * 32
    box = (x, y, x + 24, y + 32)
    flat = colours.crop(box).tobytes()
    return [None if not number else tuple(c >> 3 for c in flat[3 * k:3 * k + 3])
            for k, number in enumerate(indexed.crop(box).tobytes())]


def off(sess, image, event, row):
    """How many of its pixels are not the CharSet's."""
    seen = drawing(sess, image, event)
    return sum(want is not None and want != tuple(c >> 3 for c in seen[3 * k:3 * k + 3])
               for k, want in enumerate(pose(DRAWN.index(event), row)))


def looks(sess, *rows):
    sess.run(1)
    image = sess.image().convert("RGB")
    return {event: off(sess, image, event, row)
            for event, row in zip(DRAWN, rows)}


def ask(sess, side, done):
    """A on who is at `side`, until its page turns `done` on."""
    sess.run(4, holding=(side,))
    for _ in range(INSIST):
        sess.press("a")
        if sess.running_a_page():
            break
    sess.until("its page", lambda: sess.switch(done), 600)
    sess.run(8)


def test_what_is_seen_has_the_charset_s_colours(core):
    sess = guided(core, "Menagerie", MENAGERIE, seen=True)
    sess.until_control()
    assert looks(sess, UP, RIGHT, DOWN, DOWN) == RIGHT_COLOURS
    ask(sess, "right", KEEPER_DONE)
    assert looks(sess, UP, LEFT, RIGHT, RIGHT) == RIGHT_COLOURS
    ask(sess, "up", BELL_DONE)
    assert looks(sess, UP, LEFT, UP, RIGHT) == RIGHT_COLOURS
