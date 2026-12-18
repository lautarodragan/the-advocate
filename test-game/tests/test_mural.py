"""A `ChangePBG` on a map whose panorama is the map: the mural, map 230,
which goes painted, and the copybook, map 231, whose pictures are drawn
into its panorama.

A painted map —`Way::Painted` in Wally, `runtime/painted.s`— keeps in VRAM
the cells the screen shows. Until 2026-12-17 it carried one painting, and a
`ChangePBG` to another kept it: Sunset Over Imdahl's doors never opened.
Now the converter draws every painting the map's pages name in the same
palettes, and a swap sends the cells that differ and are in view over the
ones there were, a few each vblank, with the screen on and the game
running. See `tasks/a-painted-map-keeps-its-first-painting.md` in the tasks
repository.

The mural is 28x20 cells of nothing over `Mural`, every 8x8 cell of it
unlike any other, so one in another's place shows; `Postern` is the same
with its door open, and `Nocturne` every cell in the night's colours.
`Awning`, a picture that stays still over the map, is drawn into the three.
The painter's pages, one a case, do the swaps. No colour is lost, so **the
screen is held against the paintings' files**, cell by cell, and the
goldens are for what goes over them.

The copybook has grass where the hero stands, which keeps its map in mode
3, and its copyist takes the awning down before asking for one copy.

Seen red with the runtime's swap taken out, which is what the console did
before: everything but the two that ask for `Mural`.
"""

import os

import pytest
from PIL import Image

from rm2k_snes_harness import golden
from rm2k_snes_harness.retro import fifteen_bits

from battle import Fight, until_the_battle
from play import (forget_saves, load, open_the_pause_menu, playing,
                  save_through_the_menu, tap)

MURAL, COPYBOOK = 230, 231
# What the pages say: where the case is.
STAGE = 2441
PAINTINGS = ("Mural", "Postern", "Nocturne")
ROOT = os.path.join(os.path.dirname(__file__), "..")
# The awning's box on the map, in pixels, and how far around a character's
# cell its drawing goes.
AWNING = (136, 88, 280, 124)
# A door goes up in two ticks, and a screen where every cell changes in
# under twenty: 32 columns of 28 rows, two or so a vblank.
DOOR_TICKS, SCREEN_TICKS = 3, 20


def cells(pixels, width, x0, y0):
    """The pixels of the 8x8 cell at `(x0, y0)`."""
    return [pixels[(y0 + y) * width + x0 + x] for y in range(8) for x in range(8)]


FILES = {}


def painting(name):
    """Each cell of a painting's file, by its place."""
    if name not in FILES:
        with Image.open(os.path.join(ROOT, "Panorama", name + ".png")) as image:
            width, height = image.size
            pixels = fifteen_bits(image)
        FILES[name] = {(x, y): cells(pixels, width, x * 8, y * 8)
                       for x in range(width // 8) for y in range(height // 8)}
    return FILES[name]


def covered(sess, x, y):
    """Whether something is drawn over the painting at the map's pixel
    `(x, y)`'s cell: the awning or a character."""
    def inside(left, top, right, bottom):
        return left - 8 < x < right and top - 8 < y < bottom
    if inside(*AWNING):
        return True
    hero = sess.word("hero_x"), sess.word("hero_y")
    stands = [hero, (16 * 16, 12 * 16), (11 * 16, 12 * 16)]
    return any(inside(a - 8, b - 20, a + 24, b + 20) for a, b in stands)


def place(sess):
    return sess.word("camera_x"), sess.word("camera_y")


def shown(sess, camera=None):
    """Which paintings each whole cell on the screen can be of, as a set of
    names each; the covered ones are left out. `camera` is where the screen
    on show was built for, if it has moved since."""
    image = sess.image()
    width, height = image.size
    pixels = fifteen_bits(image)
    left, top = camera or place(sess)
    out = {}
    for my in range(-(-top // 8), (top + height) // 8):
        for mx in range(-(-left // 8), (left + width) // 8):
            if covered(sess, mx * 8, my * 8):
                continue
            cell = cells(pixels, width, mx * 8 - left, my * 8 - top)
            out[mx, my] = {name for name in PAINTINGS
                           if painting(name).get((mx, my)) == cell}
    assert len(out) > 400, "only %d cells to look at" % len(out)
    return out


def all_of(sess, name):
    return all(name in names for names in shown(sess).values())


def assert_shows(sess, name, when):
    wrong = {at: names for at, names in shown(sess).items() if name not in names}
    assert not wrong, "%s, %d cells are not %s's: %s" % (
        when, len(wrong), name, sorted(wrong.items())[:4])


def stage(sess, number, limit=600):
    sess.until("stage %d" % number,
               lambda: sess.variable(STAGE) == number, limit, seen=True)


def settle(sess, name, limit):
    """The ticks until the whole screen is `name`, every cell on the way one
    of the paintings': never black, never another place's."""
    for k in range(limit + 1):
        lost = {at for at, names in shown(sess).items() if not names}
        assert not lost, "tick %d: %d cells are no painting's: %s" % (
            k, len(lost), sorted(lost)[:4])
        if all_of(sess, name):
            return k
        sess.advance()
    raise AssertionError("%d ticks and the screen is not %s" % (limit, name))


def on_the_mural(core, case):
    sess = playing(core, case)
    sess.until("on the mural", lambda: sess.map_() == MURAL
               and not sess.byte("fade"), 600)
    assert sess.byte("PAINT_ON"), "the mural did not go painted"
    return sess


def lit(sess):
    """The screen at its whole brightness, and the tick that shows it."""
    sess.until("the whole brightness",
               lambda: sess.byte("brightness") == 15 and not sess.byte("fade"), 300)
    sess.run(2)


def swapped(sess, image):
    sess.until("the swap", lambda: sess.byte("PANO_IMG") == image, 600,
               seen=True)


def test_a_door_opens(core):
    sess = on_the_mural(core, "mural-door")
    stage(sess, 1)
    assert_shows(sess, "Mural", "on arriving")
    golden("mural-shut", sess.image(), core)
    swapped(sess, 1)
    took = settle(sess, "Postern", DOOR_TICKS)
    assert took, "the door was open before it was asked for"
    stage(sess, 2)
    golden("mural-open", sess.image(), core)


def test_a_swap_with_a_tint_and_a_pan(core):
    """In one page, with no wait between them: the tint fades, the camera
    pans and the painting changes at once."""
    sess = on_the_mural(core, "mural-tint")
    stage(sess, 1)
    before = sess.word("camera_x")
    stage(sess, 2)
    assert sess.word("camera_x") != before, "the camera did not pan"
    golden("mural-night-tinted", sess.image(), core)


def test_a_swap_behind_the_black_shows_whole(core):
    sess = on_the_mural(core, "mural-black")
    swapped(sess, 2)
    lit(sess)
    assert_shows(sess, "Nocturne", "as the screen comes back")


def test_coming_back_to_the_map_shows_its_own(core):
    """A page that swaps and teleports on the next command, and comes back:
    entering a map undoes a `ChangePBG`."""
    sess = on_the_mural(core, "mural-away")
    stage(sess, 2, 1200)
    assert sess.map_() == MURAL and sess.byte("PANO_IMG") == 0
    assert_shows(sess, "Mural", "back on the mural")


def test_swaps_while_the_hero_walks(core):
    """Three swaps every 24 ticks, faster than a whole screen goes up, with
    the hero walking every way: every cell in view is always one of the
    paintings' in its own place, the columns and rows that come in too; no
    tick is lost; and each painting gets to every part of the screen."""
    sess = on_the_mural(core, "mural-gusts")
    lost, cameras, dark = sess.word("lost_frames"), set(), set()
    for direction, ticks in (("up", 80), ("left", 90), ("down", 120), ("right", 150),
                             ("up", 60), ("down", 40)):
        for tick in range(ticks):
            # What a tick builds is on the screen in the next one.
            before = place(sess)
            sess.advance(direction)
            cameras.add(before)
            if tick % 3:
                continue
            view = shown(sess, before)
            wrong = [at for at, names in view.items() if not names]
            assert not wrong, "camera %s: %d cells are no painting's: %s" % (
                before, len(wrong), wrong[:4])
            dark |= {at for at, names in view.items() if names == {"Nocturne"}}
    assert len({x for x, _ in cameras}) > 60 and len({y for _, y in cameras}) > 40, (
        "the camera hardly moved")
    assert sess.word("lost_frames") == lost, "the swaps lost ticks"
    assert len(dark) > 700, "the night got to only %d cells" % len(dark)


def test_the_painting_stays_after_a_menu_a_battle_and_a_load(core):
    sess = on_the_mural(core, "mural-door")
    try:
        stage(sess, 2)
        sess.until_control()
        sess.walk_until_blocked("left")
        sess.press("a")             # the lamplighter, who brings the night
        swapped(sess, 2)
        took = settle(sess, "Nocturne", SCREEN_TICKS)
        assert took > DOOR_TICKS, "every cell of the screen in %d ticks" % took
        stage(sess, 2)
        sess.until_control()
        golden("mural-night", sess.image(), core)

        open_the_pause_menu(sess)
        tap(sess, "b")
        sess.until_control()
        lit(sess)
        assert_shows(sess, "Nocturne", "back from the menu")

        save_through_the_menu(sess, 0)
        lit(sess)
        assert_shows(sess, "Nocturne", "the game saved")

        sess.walk_until_blocked("right")
        sess.press("a")             # the critic, who fights
        until_the_battle(sess)
        fight = Fight(sess)
        fight.play_out()
        fight.close()
        sess.until_control(1200)
        lit(sess)
        assert_shows(sess, "Nocturne", "back from the battle")

        load(sess, 0)
        lit(sess)
        assert sess.map_() == MURAL
        assert sess.byte("PANO_IMG") == 2, "the saved game lost the painting"
        assert_shows(sess, "Nocturne", "the saved game loaded")
    finally:
        forget_saves(sess)


@pytest.mark.parametrize("at,name,awning", (
    (1, "mural", True), (2, "postern", True), (3, "nocturne-bare", False),
    (4, "nocturne", True), (5, "mural", True)))
def test_the_pictures_that_are_up_are_in_each_copy(core, at, name, awning):
    """The copybook's copyist: the awning is in every copy but the one asked
    for after erasing it, and back in the next."""
    sess = playing(core, "copybook")
    sess.until("on the copybook", lambda: sess.map_() == COPYBOOK
               and not sess.byte("fade"), 600)
    assert sess.byte("PANO_ON") == 3, "the copybook's panorama has no layer of its own"
    stage(sess, at)
    red = sum(1 for r, g, b in fifteen_bits(sess.image()) if r > 18 and g < 8 and b < 9)
    assert (red > 200) == awning, "%d pixels of the awning's red" % red
    golden("copybook-" + name, sess.image(), core)
