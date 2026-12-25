"""A message without its background, over a panorama: RM2k writes its letters
straight over whatever is there.

On the console the letters are BG2's, and so is a panorama in mode 3, which
is not there under them: each letter's cell would show black. taro's, on
2026-12-24: the map and its panorama as one picture where they can be, and
where they cannot, a box with its background and a line in the build's log.
`text_over.rs` in Wally says which, and `bare_boxed` in
`runtime/message_place.s` gives the box its background.

* **The canvas**, map 880: a painting as big as the map, `Quilt`, which does
  not move against it. The painter's words go over the painting itself, and
  the painting is in BG1.
* **The pier**, map 881: `Stars`, which a page swaps for another sky, so it
  stays apart from the map. The ferryman speaks over the grass, with
  the sky beside his words; again, while the sky is swapped; high up, where
  the sky would be behind them, and that is a box; and there again with the
  screen black, where the black under the letters is what RM2k shows: by a
  tint, and by a black picture at transparency 0. And with a blank face set,
  in its box as without one.
* **The easel**, map 825: a painting as big as the map too, but a page swaps
  it for another, so it stays apart, and its critic speaks in a box.

**`release` types colours**, and there nothing is carried beside the letters:
the sky is lost on the whole of each line, so the ferryman's words over the
grass are in a box too. The `test-vblank` cartridge does not, and there they
are bare, the sky beside them the one of the screen without the box.

Red before: every letter over the painting and the sky was on black.

A choice is not given a background, over a panorama or not: that is the
bidder's, in `test_panorama_behind_messages.py`.

What it does not cover: a panorama that moves against the map, which is boxed
by the same rule; a map that loops; and a panorama a map only gets from a
page.
"""

from rm2k_snes_harness import MESSAGE_SHOWN, Session, golden

from arrival import guided
from play import walk_and_talk

CANVAS, PIER, EASEL = 880, 881, 825
PROBE = "test-vblank"
BLACK = (0, 0, 0)
BARE = 0x04                 # `MSG_BARE`, in runtime/far_ram.s
CELL = 8
# The first line of the window at each place: `message_place.s`.
TOP, MIDDLE, BOTTOM = 0, 72, 144
# Where the grass of the pier ends on the screen, with the hero where the
# guide leaves him: column 13 of the map, the camera at 40.
GRASS_ENDS = 13 * 16 - 40


def shown(sess):
    sess.until("a box up", lambda: sess.byte("msg_open")
               and sess.byte("msg_state") == MESSAGE_SHOWN
               and not sess.byte("msg_upload"), 600)
    sess.run(30)
    return sess.image().convert("RGB")


def bare(sess):
    return bool(sess.byte("MSG_PLACE") & BARE)


def changed(one, other, window):
    """The pixels where two screens differ, without the window's bottom row,
    where the arrow blinks."""
    a, b = one.load(), other.load()
    return [(x, y) for y in range(one.height) for x in range(one.width)
            if a[x, y] != b[x, y] and y < window + 9 * CELL]


def on_the_probe(core, case, where):
    sess = Session(core, case=case, on=PROBE)
    sess.until("on map %d" % where, lambda: sess.map_() == where
               and sess.has_control() and not sess.byte("fade"), 900)
    sess.run(20)
    return sess


def test_the_words_go_over_the_painting(core):
    sess = guided(core, "Canvas", CANVAS, seen=True)
    sess.run(20)
    assert sess.byte("PANO_ON") == 0, "the painting is a layer of its own"
    closed = sess.image().convert("RGB")
    walk_and_talk(sess, "up")
    box = shown(sess)
    assert bare(sess), "the words are in a box"
    ink = changed(box, closed, BOTTOM)
    colours = {box.getpixel(at) for at in ink}
    # The letters' rows of colour and their shadow, and nothing else: every
    # other pixel of the lines is the painting's.
    assert len(colours) <= 13, "more than the text's colours: %s" % colours
    cells = {(x // CELL, y // CELL) for x, y in ink}
    of_cells = 64 * len(cells)
    assert len(ink) < of_cells * 2 // 3, (
        "%d pixels of the letters' %d changed: their cells are not the "
        "painting's" % (len(ink), of_cells))
    golden("canvas", box, core)


def test_the_words_over_the_grass_keep_the_sky_beside(core):
    sess = on_the_probe(core, "pier", PIER)
    assert sess.byte("PANO_ON") == 3, "the sky is not BG2"
    closed = sess.image().convert("RGB")
    walk_and_talk(sess, "up")
    for lines in (1, 2):
        box = shown(sess)
        assert bare(sess), "over the grass, and in a box"
        golden("pier-bare-%d" % lines, box, core)
        if lines == 2:
            sess.until("the day", lambda: sess.byte("PANO_IMG") == 1, 300)
            sess.run(60)
            assert sess.byte("msg_open"), "the day closed the box"
            swapped = sess.image().convert("RGB")
        ink = changed(box, closed, MIDDLE)
        first = MIDDLE + CELL
        assert min(y for x, y in ink) >= first
        assert max(y for x, y in ink) < first + 16 * lines
        assert max(x for x, y in ink) < GRASS_ENDS, "the sky is lost"
        sess.press("a")
    # Swapped under the letters, no cell shows the new sky's tiles in the old
    # one's places: its lines are the sky's, the letters' or black.
    sess.until("the box up in the sky",
               lambda: sess.byte("MSG_PLACE") & 3 == 0, 300)
    after = shown(sess)
    ink = {box.getpixel(at) for at in ink}
    odd = [(x, y) for x, y in changed(swapped, after, MIDDLE)
           if y >= MIDDLE + CELL and swapped.getpixel((x, y)) not in ink | {BLACK}]
    assert not odd, "%d pixels of another sky, the first at %s" % (
        len(odd), odd[0])


def over_the_sky_and_in_the_dark(core, sess, goldens=False):
    """The ferryman's last two boxes."""
    box = shown(sess)
    assert not bare(sess), "the words are over the sky with no box"
    if goldens:
        golden("pier-boxed", box, core)
    sess.press("a")
    sess.until("the dark", lambda: not (sess.byte("tint_r") or sess.byte("msg_open")), 300)
    dark = shown(sess)
    assert bare(sess), "a box in the dark"
    # The letters, and black all around them.
    ink = [(x, y) for y in range(CELL, 9 * CELL) for x in range(dark.width)
           if dark.getpixel((x, y)) != BLACK]
    assert ink and max(y for x, y in ink) < CELL + 16
    if goldens:
        golden("pier-dark", dark, core)
    sess.press("a")
    # The same black, of a picture at transparency 0: the tint is neutral.
    sess.until("the dark of a picture", lambda: sess.byte("DIM_BLACK"), 300)
    black = shown(sess)
    assert bare(sess), "a box under a black picture"
    assert all(black.getpixel((x, y)) == BLACK for y in range(9 * CELL, black.height)
               for x in range(black.width)), "the picture is not black"


def test_the_words_over_the_sky_are_in_a_box(core):
    sess = on_the_probe(core, "pier", PIER)
    walk_and_talk(sess, "up")
    for _ in range(2):
        shown(sess)
        sess.press("a")
    sess.until("the box up in the sky",
               lambda: sess.byte("MSG_PLACE") & 3 == 0, 300)
    over_the_sky_and_in_the_dark(core, sess, goldens=True)


def test_with_colours_the_whole_line_counts(core):
    """`release`, where nothing is carried beside the letters: the words over
    the grass are in a box too, for the sky at their side."""
    sess = guided(core, "Pier", PIER, seen=True)
    walk_and_talk(sess, "up")
    for _ in range(2):
        shown(sess)
        assert not bare(sess), "the sky is black beside the words"
        sess.press("a")
    sess.until("the box up in the sky",
               lambda: sess.byte("MSG_PLACE") & 3 == 0, 300)
    over_the_sky_and_in_the_dark(core, sess)
    sess.press("a")
    # And a face with nothing drawn, which leaves room and changes nothing
    # else: the words are over the sky, in their box.
    sess.until("the light", lambda: not sess.byte("DIM_BLACK"), 300)
    shown(sess)
    assert sess.byte("MSG_FACE_SIDE") and not sess.byte("MSG_FACE_DRAW")
    assert not bare(sess), "a blank face took the box off"


def test_a_painting_a_page_swaps_stays_apart(core):
    sess = guided(core, "Easel", EASEL)
    while sess.cell()[0] < 16:
        sess.advance("right")
    sess.run(20)
    sess.advance("up")
    sess.run(20)
    assert sess.byte("PANO_ON") == 3, "the easel's painting is not BG2"
    walk_and_talk(sess, "up")
    shown(sess)
    assert not bare(sess), "the critic's words are over nothing"
