"""A cable car on the layer above the hero, baked into a ChipSet out of a
picture: the depot, map 61.

A port that has a picture which never moves over a map —one shown with
`ShowPicture` and anchored there— can turn it into tiles of the layer
above: a ChipSet of its own, with the picture scaled by nearest neighbour
as RM2k does, cut into 16x16 cells and put into upper slots, the colours
the drawing brings badly keyed left out. Here it is ChipSet 9, `Depot`,
`ChipSet/Depot.png` and its record in `src/db/chipsets.json`: the
Exterior with `Picture/Gondola` at half its size in slots 100 on, and the
depot draws the car with them, its cable across the whole map. Those
slots have the "above the hero" star. Until 2026-12-12 the image was
built on every build from a recipe, `patches/manual/ChipSet/0009.json`,
by the converter's `chipsets.rs`; it is the one that recipe built.

The guide's "Depot" lands the hero under the car's hull. What is asked is
what the ChipSet and the converter have to get right on the screen:

* that the car **is drawn where it goes**: each 8x8 cell of the screen
  that the picture, scaled, covers whole is compared pixel by pixel, at 15
  bits, with the picture itself —a source that goes through neither the
  ChipSet, nor the converter, nor the ROM—;
* that the hero shows **underneath**: under the hull none of their own
  colours shows, and four cells to the left, out from under it, they do.
  Without the star the converter would bake the car into the background
  and the hero would be drawn on top, with the car's pixels the same.

It came from A Blurred Line's `tests/abl/test_hover_tram.py`, in the ports,
on 2026-11-30, where its Hover-Tram on map 32 is that game's picture baked
the same way, and two test pages put the hero under it and beside it.
"""

import os

from PIL import Image

from arrival import guided

DEPOT = 61
UNDER = (20, 15)
BESIDE = (16, 15)
# Where the drawing's pixel (0, 0) lands on the map and at what scale:
# the map's cell (17, 12), where the car's first cell is, and the offset
# and scale the ChipSet was drawn with. Repeated here on purpose: if the
# ChipSet or the map moved by accident, this has to say so instead of
# following them.
X0, Y0, SCALE = 17 * 16 + 0, 12 * 16 + 2, 50
# The colour the drawing brings badly keyed, which the ChipSet leaves
# transparent: it is not part of the car.
STRAY = (255, 8, 248)
PICTURE = os.path.join(os.path.dirname(__file__), "..", "Picture", "Gondola.png")


def fifteen(colour):
    return tuple(c >> 3 for c in colour[:3])


def scaled():
    """The picture at the recipe's scale, by nearest neighbour sampled at
    each pixel's centre, as RM2k scales it: a dict of map pixel to
    colour, the transparent ones left out."""
    pic = Image.open(PICTURE)
    palette = pic.getpalette()
    width, height = pic.width * SCALE // 100, pic.height * SCALE // 100
    pixels = pic.load()
    out = {}
    for y in range(height):
        for x in range(width):
            index = pixels[int(pic.width / width * (x + 0.5)),
                           int(pic.height / height * (y + 0.5))]
            colour = tuple(palette[index * 3:index * 3 + 3])
            if index and colour != STRAY:
                out[(X0 + x, Y0 + y)] = colour
    return out


def arrived(core):
    sess = guided(core, "Depot", DEPOT, seen=True)
    sess.until("control", sess.has_control, 600, seen=True)
    assert sess.cell() == UNDER, sess.cell()
    return sess


def test_the_car_is_drawn_where_it_goes(core):
    sess = arrived(core)
    camera = (sess.word("screen_x"), sess.word("camera_y"))
    car = scaled()
    screen = sess.image().convert("RGB").load()
    cells, wrong = 0, []
    for cy in range(0, 224, 8):
        for cx in range(0, 256, 8):
            places = [(cx + x, cy + y) for y in range(8) for x in range(8)]
            if not all((px + camera[0], py + camera[1]) in car for px, py in places):
                continue
            cells += 1
            for px, py in places:
                if fifteen(screen[px, py]) != fifteen(car[(px + camera[0], py + camera[1])]):
                    wrong.append((px, py))
    assert cells > 40, (
        "the car covers only %d whole cells of the screen, with the camera "
        "at %s: it is not where the test looks" % (cells, camera))
    assert not wrong, (
        "%d pixels of the %d cells the car covers whole are not the "
        "picture's, the first at %s" % (len(wrong), cells, wrong[:4]))


def test_the_hero_shows_below_the_car(core):
    """The hero is always drawn at the same place on the screen —the camera
    follows them, away from the map's edges—, so their box is the same in
    both captures."""
    sess = arrived(core)
    covered = sess.image().convert("RGB")
    for _ in range(60):
        if sess.cell() == BESIDE:
            break
        sess.run(1, holding=("left",))
    sess.until("the step over", sess.has_control, 60)
    sess.run(4)
    assert sess.cell() == BESIDE, sess.cell()
    visible = sess.image().convert("RGB")

    box = (128 - 12, 112 - 16, 128 + 12, 112 + 16)

    def colours(image, rect):
        return set(image.crop(rect).get_flattened_data())

    # The hero's own colours: what their box has out from under the car that
    # the bare field next to them has not, and that the car does not paint
    # anywhere around the box they stood in under it.
    field = (box[0] + 40, box[1], box[2] + 40, box[3])
    theirs = colours(visible, box) - colours(visible, field)
    for around in ((0, 0, 256, box[1]), (0, box[3], 256, 224),
                   (0, box[1], box[0], box[3]), (box[2], box[1], 256, box[3])):
        theirs -= colours(covered, around)
    assert theirs, (
        "no colour belonging only to the hero could be isolated: without "
        "that this test says nothing, so it fails instead")
    left = theirs & colours(covered, box)
    assert not left, (
        "under the car, %d colour(s) of the hero's (%s) still show: the "
        "car's tiles lost the star and were baked under the hero"
        % (len(left), sorted(left)[:4]))
