"""A light in the dark: a black picture of the whole screen with a hole.

`Picture/Glow` is RM2k's whole screen of black with an oval of its
transparent colour round where the hero stands, shown with the screen at 5 %:
RM2k shows the map through the oval, and black —at 5 %, almost— around it. A
picture that big is drawn in BG1 with the map hidden, so its hole was as
black as the rest: Ib's candle, on its map 122. Now it is not drawn: the
console blacks the screen outside a window whose edges change line by line,
`screen_hole.s` in the runtime. The 5 % is what it leaves out.

The cellar, map 830: the Lamplighter, to the right, puts it up and says so;
the Snuffer, to the left, takes it down; the Draper, below, shows `Curtain`
over it for a second, a big picture of a higher number; and the Whisperer,
above, talks without a window. The Digger leads to the burrow, 831, with the
picture shown on the other side of the `Teleport`, as Ib does; there a
Duelist, and a Ladder back, which leaves the picture behind.

What each test holds up is the whole screen: where the hole is, what the same
place shows without the picture, pixel by pixel, and everywhere else black.
Each picture of the place without it is taken standing the same.
"""

from arrival import guided
from battle import step
from play import (INSIST, close_the_boxes, open_the_pause_menu, talk, tap,
                  walk_and_talk)

CELLAR, BURROW = 830, 831
UP, TOLD, COVERED, LIT_THERE, FOUGHT, BACK = range(3170, 3176)
WIDTH, HEIGHT = 256, 224
# What the console's screen shows of RM2k's, from the hero: 24 columns and 8
# lines in, unscaled, as a picture that goes with the map.
LEFT, TOP = 24, 8
# The message window's lines, at the bottom of the screen.
WINDOW = 144


def inside(x, y):
    """Whether the hole is on the console's pixel: the oval `Glow` was drawn
    with."""
    x, y = x + LEFT, y + TOP
    return ((x - 152 - (y - 112) // 4) ** 2 / 34 ** 2
            + (y - 112) ** 2 / 40 ** 2) <= 1


HOLE = [[inside(x, y) for x in range(WIDTH)] for y in range(HEIGHT)]


def shot(sess):
    """The screen, two frames on: a picture is up on the one after its
    command."""
    sess.console.hold()
    sess.console.run(3)
    return sess.image().convert("RGB").copy()


def wrong(lit, whole, lines=range(HEIGHT)):
    """How many pixels of `lit` are not `whole`'s in the hole and black out
    of it, on `lines`."""
    lit, whole = lit.load(), whole.load()
    return sum(lit[x, y] != (whole[x, y] if HOLE[y][x] else (0, 0, 0))
               for y in lines for x in range(WIDTH))


def facing(sess, direction):
    for _ in range(4):
        sess.advance(direction)
    sess.run(4)


def light(sess):
    """The Lamplighter's picture, with his box closed."""
    walk_and_talk(sess, "right")
    sess.until("the picture up", lambda: sess.switch(UP), 300, seen=True)
    close_the_boxes(sess)


def test_the_map_is_seen_through_the_hole_and_the_rest_is_black(core):
    sess = guided(core, "Cellar", CELLAR, seen=True)
    facing(sess, "right")
    whole = shot(sess)
    light(sess)
    assert wrong(shot(sess), whole) == 0

    facing(sess, "left")
    lit = shot(sess)
    walk_and_talk(sess, "left")
    sess.until("the picture down", lambda: not sess.switch(UP), 300, seen=True)
    sess.until_control()
    whole = shot(sess)
    assert not any(max(whole.getpixel((x, y))) == 0 and HOLE[y][x]
                   for x, y in ((128, 104), (128, 80))), "the map is not back"
    assert whole.getpixel((8, 8)) != (0, 0, 0), "the dark did not go"
    assert wrong(lit, whole) == 0


def test_a_message_is_over_the_dark(core):
    """The window whole on its lines, letters and sides; above it, the same
    hole. Against the same box with the picture taken out from under it, by
    hand: nothing in the game shows it so."""
    sess = guided(core, "Cellar", CELLAR, seen=True)
    walk_and_talk(sess, "right")
    sess.until("the box", sess.box_up, 300, seen=True)
    sess.run(30)
    lit = shot(sess)
    sess.console.write_ram(sess._ram("HOLE_NUM"), bytes([0]))
    sess.run(2)
    whole = shot(sess)
    assert wrong(lit, whole, range(WINDOW)) == 0
    # But for its arrow, which blinks.
    box = (0, WINDOW, WIDTH, HEIGHT - 8)
    assert lit.crop(box).tobytes() == whole.crop(box).tobytes()


def test_a_message_without_its_window_is_read(core):
    """Its letters are the map's layer's, and would be black: its lines are
    not."""
    sess = guided(core, "Cellar", CELLAR, seen=True)
    light(sess)
    walk_and_talk(sess, "up")
    sess.until("the box", sess.box_up, 300, seen=True)
    sess.run(30)
    lit = shot(sess).load()
    white = sum(min(lit[x, y]) > 140
                for y in range(WINDOW, HEIGHT) for x in range(WIDTH))
    assert white > 100, "the letters are not seen: %d white pixels" % white
    assert all(lit[x, y] == (0, 0, 0) for y in range(WINDOW)
               for x in range(WIDTH) if not HOLE[y][x])


def test_a_big_picture_over_it_goes_and_it_is_back(core):
    sess = guided(core, "Cellar", CELLAR, seen=True)
    light(sess)
    facing(sess, "down")
    lit = shot(sess)
    walk_and_talk(sess, "down")
    sess.until("the curtain", lambda: sess.switch(COVERED), 300, seen=True)
    curtain = shot(sess).getcolors()
    assert len(curtain) == 1 and curtain[0][1] != (0, 0, 0), (
        "the curtain, of a higher number, does not cover the screen")
    sess.until("the curtain gone", lambda: not sess.switch(COVERED), 300,
               seen=True)
    sess.until_control()
    sess.run(4)
    assert shot(sess).tobytes() == lit.tobytes()


def test_the_menu_leaves_it_where_it_was(core):
    sess = guided(core, "Cellar", CELLAR, seen=True)
    light(sess)
    lit = shot(sess)
    open_the_pause_menu(sess)
    sess.console.run(10)
    menu = sess.image().convert("RGB")
    menu = menu.load()
    assert sum(menu[x, y] != (0, 0, 0) and not HOLE[y][x]
               for y in range(HEIGHT) for x in range(WIDTH)) > 1000, (
        "the menu is in the dark too")
    for _ in range(INSIST):
        tap(sess, "b")
        if not sess.byte("menu_open"):
            break
    sess.until_control()
    sess.run(4)
    assert shot(sess).tobytes() == lit.tobytes()


def test_shown_past_a_teleport_and_gone_with_the_next(core):
    """The burrow is lit from its first frame, after a fight too, and the
    cellar is not when the hero goes back up."""
    sess = guided(core, "Cellar", CELLAR, seen=True)
    step(sess, "up")
    walk_and_talk(sess, "right")
    sess.until("the burrow", lambda: sess.map_() == BURROW, 600, seen=True)
    sess.until("the burrow lit", lambda: sess.switch(LIT_THERE), 600,
               seen=True)
    sess.until_control()
    facing(sess, "right")
    lit = shot(sess)
    dark = sum(lit.getpixel((x, y)) == (0, 0, 0)
               for y in range(HEIGHT) for x in range(WIDTH) if not HOLE[y][x])
    assert dark == sum(not h for row in HOLE for h in row)
    assert len({lit.getpixel((x, y)) for y in range(HEIGHT)
                for x in range(WIDTH) if HOLE[y][x]}) > 10, (
        "nothing is seen through the hole")

    talk(sess, "right")
    for frame in range(6000):
        sess.console.hold(*(("a",) if frame % 9 == 0 else ()))
        sess.console.run(1)
        if sess.switch(FOUGHT) and sess.has_control():
            break
    else:
        raise AssertionError("the duel did not end")
    sess.console.hold()
    sess.run(20)
    assert shot(sess).tobytes() == lit.tobytes()

    walk_and_talk(sess, "left")
    sess.until("back in the cellar", lambda: sess.switch(BACK), 600, seen=True)
    sess.until_control()
    assert shot(sess).getpixel((8, 8)) != (0, 0, 0), "the dark came along"
