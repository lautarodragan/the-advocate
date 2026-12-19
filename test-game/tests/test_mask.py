"""A piece of the map's own wall, shown as a picture over a figure that walks
behind it: the casement, map 451, whose event runs on arrival.

The room is the panorama `Mural`, under the light of `Night`, which the
converter draws into it. `Casement`, picture 2, is a piece of the same mural
with a hole in it, and `Passer`, picture 1, walks past: RM2k shows the higher
number over the lower, so the figure is seen only through the hole. The
console's objects have neither the light nor the mural's colours, so the piece
goes **behind the map**, at priority 0 and first in OAM, where all it does is
hide the figure —`PIC_MASK` in `runtime/picture_far.s`—: the screen is, to the
pixel, the room's wherever the casement covers. Desert Nightmare's warehouse,
map 21, has a window like it; see the task
`desert-nightmare-the-shadow-at-the-warehouse-window-does-not-walk` in the
tasks repository.

And the number 1 is several pictures: `Passer`, `Watcher` —the figure, facing
out— and at the end `Night`, the light the scene had under number 3. The map can have one drawing under
a number, so the two figures go as objects and the light is the map's; and
showing it takes the figure that was up away. See `map_pictures.rs` in
rm2k-snes-convert and the task
`of-several-pictures-under-one-number-the-map-keeps-one-and-loses-the-rest`.

And the marquee's title, picture 4, is over all of it: one that would go in the
background layer and hide the map, and goes over it if the map loses nothing
—see `test_titles_over_the_map.py`—. The map has both, so the two sets go in
together, the casement cut on another grid of blocks, and still hiding.

In snes9x and in bsnes. Seen red with the tools before the change: the
casement and the one facing out were not shown, and the figure stood on the
wall.
"""

from PIL import ImageChops
from rm2k_snes_harness import golden

from play import boot, go_to

STEP = 2941
# The casement's hole, in the map's pixels.
HOLE = (176, 40, 208, 64)


def on_screen(sess, box):
    left, top = sess.word("camera_x"), sess.word("camera_y")
    return (box[0] - left, box[1] - top, box[2] - left, box[3] - top)


def test_a_figure_walks_behind_a_piece_of_the_map(core):
    sess = boot(core)
    go_to(sess, "Casement")

    def at_step(step):
        sess.until("step %d" % step, lambda: sess.variable(STEP) == step, 900,
                   seen=True)
        for _ in range(2):
            sess.advance()
        return sess.image().convert("RGB")

    def changed(a, b):
        return ImageChops.difference(a, b).getbbox()

    hidden = at_step(1)
    assert not sess.console.ram(sess._ram("BIG_FLAGS"), 1)[0] & sess.symbol("BIG_ON"), (
        "the title hides the map")
    # Halfway, in the hole: nothing outside it changes while the figure walks.
    hole = on_screen(sess, HOLE)
    seen = False
    while sess.variable(STEP) == 1:
        sess.advance()
        box = changed(hidden, sess.image().convert("RGB"))
        if box:
            seen = True
            assert (box[0] >= hole[0] and box[1] >= hole[1]
                    and box[2] <= hole[2] and box[3] <= hole[3]), (
                "the figure is seen at %s, outside the hole, %s" % (box, hole))
    assert seen, "the figure never came to the hole"
    at_step(2)
    golden("casement-passing", sess.image(), core)
    at_step(3)
    golden("casement-watching", sess.image(), core)
    assert changed(hidden, at_step(4)) is None, "gone behind the wall"
    assert changed(hidden, at_step(5)) is None, (
        "the casement is the wall, with the room's light: taking it down "
        "changes nothing")
    assert changed(hidden, at_step(6)) is not None, "the figure, nothing over it"
    assert changed(hidden, at_step(7)) is None, (
        "the light under the figure's number takes it away")
