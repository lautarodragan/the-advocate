"""A terrain's bush depth on a map past palette 3: the thicket.

Terrain 5, the Thicket, has `bush_depth` "third": RM2k draws the lowest
third of a character standing on it, 10 of its 32 rows, at half its opacity.
The console's colour math mixes **every** object in palettes 4 to 7, so on a
map whose characters fit in 0 to 3 the hero's feet go again in one of those
—`bush_oam` in `runtime/terrain_steps.s`, and the ports'
`test_book_of_three_bush.py` and `test_vampires_dawn_bush.py`—. The thicket,
map 40, is not one: six folk along the top and the hero take palettes up to
6. There the feet are mixed by their place on the screen, inside the PPU's
window 2 —`runtime/bush_window.s`—:

* on his own, half of him over the ground, on the ten rows and on no other,
  and the folk whole;
* under a message window, the same, in a frame of its own too;
* beside someone, the columns the other's frame takes are left out, and
  above someone, whose head covers his feet, all of them: whoever else is
  there is never mixed.

Until 2026-12-24 the feet were opaque there, and this guarded that.

Row 7 is grass from x 13 to the east and thicket from x 12 to the west; the
guide's "Thicket" leaves the hero on the grass, facing it. Folk 4 and 5
stand on (10, 3) and (12, 3), and both talk.
"""

from rm2k_snes_harness import core_name, golden
from rm2k_snes_harness.retro import fifteen_bits

from play import boot, go_to, open_the_pause_menu, step, tap

THICKET = 40
GRASS = (13, 7)
BUSH = (12, 7)
ROWS = 10
# The columns of the hero's object a CharSet frame draws on, and the object's
# place from its cell's corner.
FRAME = (4, 28)
LEFT, ABOVE = -8, -16


def at_the_thicket(core):
    sess = boot(core)
    go_to(sess, "Thicket")
    sess.until("control in the thicket", sess.has_control, 600)
    assert (sess.map_(), sess.cell()) == (THICKET, GRASS)
    palettes = {o[3] for o in objects(sess) if o[4] and o[1] < 224}
    assert max(palettes) >= 4, (
        "the map's characters take palettes %s: this no longer looks at a "
        "map past palette 3" % sorted(palettes))
    return sess


def objects(sess):
    """The OAM the ROM built, as (x, y, tile, palette, big) per object."""
    low = sess.console.ram(sess.cartridge.symbols["oam"], 512)
    high = sess.console.ram(sess.cartridge.symbols["oam_high"], 32)
    out = []
    for i in range(128):
        bits = high[i >> 2] >> ((i & 3) * 2)
        x = low[4 * i] | (bits & 1) << 8
        attr = low[4 * i + 3]
        out.append((x, low[4 * i + 1], low[4 * i + 2], (attr >> 1) & 7,
                    bool(bits & 2)))
    return out


def hero(sess):
    """The hero's object's corner on the screen."""
    (x, y), = [o[:2] for o in objects(sess) if o[2] == 0 and o[4]]
    return x, y


def window(sess):
    """The rectangle that is mixed, (first column, last, first line, rows),
    or `None`."""
    rows = sess.byte("BUSH_WIN")
    return rows and (sess.byte("BUSH_WIN_X0"), sess.byte("BUSH_WIN_X1"),
                     sess.byte("BUSH_WIN_Y"), rows) or None


def pixels(sess):
    """The screen at five bits a channel, by (x, y)."""
    image = sess.image()
    scale = image.width // 256
    return lambda x, y: tuple(c >> 3 for c in image.getpixel((x * scale, y)))


def half(a, b, core):
    """`a` and `b` at half, each channel rounded down, as the chip does and
    bsnes too. snes9x mixes in RGB565, whose green has a sixth bit it fills
    with the fifth's copy, its highest: with both greens from 16 up, the two
    copies add the one that rounds an odd sum up."""
    mixed = [(p + q) >> 1 for p, q in zip(a, b)]
    if core_name(core) == "snes9x" and min(a[1], b[1]) >= 16:
        mixed[1] = (a[1] + b[1] + 1) >> 1
    return tuple(mixed)


def compare(name, sess, core):
    """Each core its own golden, for how they round: see `half`."""
    golden(name + ("" if core_name(core) == "snes9x" else "-bsnes"),
           sess.image(), core)


def test_the_feet_are_half_of_the_hero_on_ten_rows(core):
    sess = at_the_thicket(core)
    # He faces the thicket from the grass; a step in, the camera is still.
    sess.run(20)
    whole, (gx, gy) = pixels(sess), hero(sess)
    assert window(sess) is None
    step(sess, "left")
    sess.run(20)
    assert sess.cell() == BUSH
    x, y = hero(sess)
    assert (x, y) == (gx - 16, gy), "the camera moved: this compares nothing"
    assert window(sess) == (x + FRAME[0], x + FRAME[1] - 1, y + 32 - ROWS, ROWS)
    seen = pixels(sess)
    mixed = 0
    # The columns he did not cover from the grass, whose ground is in `whole`.
    for row in range(32):
        for column in range(FRAME[0], FRAME[1] - 8):
            at = (x + column, y + row)
            ground, him = whole(*at), whole(gx + column, gy + row)
            got = seen(*at)
            if row < 32 - ROWS:
                assert got in (ground, him), "row %d, column %d" % (row, column)
            elif got != ground:
                assert got == half(ground, him, core), (
                    "row %d, column %d: %s, of the ground's %s and the hero's %s"
                    % (row, column, got, ground, him))
                mixed += 1
    assert mixed > ROWS * 4, "only %d pixels of the hero are mixed" % mixed
    compare("bush-by-its-place", sess, core)


def test_the_feet_stay_so_under_a_message(core):
    sess = at_the_thicket(core)
    step(sess, "left")
    step(sess, "up", 3)
    sess.run(20)
    before, there = pixels(sess), window(sess)
    assert there and there[3] == ROWS, there
    sess.press("a")
    sess.until("the box", sess.box_up, 300)
    sess.run(60)
    assert window(sess) == there
    seen = pixels(sess)
    x0, x1, y0, rows = there
    for y in range(y0 - 22, y0 + rows):
        for x in range(x0, x1 + 1):
            assert seen(x, y) == before(x, y), (x, y)
    compare("bush-by-its-place-with-a-box", sess, core)
    sess.press("a")
    sess.until_control()
    sess.run(4)
    assert window(sess) == there


def test_the_feet_stay_so_under_a_message_in_a_frame(core):
    """The fourth talks in the puppet theatre's frame, `Proscenium`, whose
    mask of the objects is its own: see `test_message_frames.py`."""
    sess = at_the_thicket(core)
    step(sess, "left", 3)
    step(sess, "up", 3)
    sess.run(20)
    before, there = pixels(sess), window(sess)
    assert there and there[3] == ROWS, there
    sess.press("a")
    sess.until("the box", sess.box_up, 300)
    sess.run(60)
    assert sess.byte("MSG_PLACE") & 0x80, "the box is not in a frame"
    assert window(sess) == there
    seen = pixels(sess)
    x0, x1, y0, rows = there
    for y in range(y0 - 22, y0 + rows):
        for x in range(x0, x1 + 1):
            assert seen(x, y) == before(x, y), (x, y)
    compare("bush-by-its-place-with-a-frame", sess, core)


def test_nobody_else_is_mixed(core):
    sess = at_the_thicket(core)
    # Around the fifth, to the cell between him and the fourth.
    step(sess, "left", 2)
    step(sess, "up", 4)
    sess.run(20)
    assert sess.cell() == (11, 3)
    x, y = hero(sess)
    assert window(sess) == (x + 12, x + 19, y + 32 - ROWS, ROWS), (
        "each neighbour's frame reaches 8 columns into the hero's")
    compare("bush-between-two", sess, core)
    # And above the fifth: his head covers the hero's feet.
    step(sess, "up")
    step(sess, "right")
    sess.run(20)
    assert sess.cell() == (12, 2)
    assert window(sess) is None
    compare("bush-above-another", sess, core)


def test_the_pause_menu_is_the_same_from_the_bush(core):
    """What the map leaves in the PPU's windows and its colour math does not
    reach the screens that open over it, nor they what the map had."""
    sess = at_the_thicket(core)

    def menu():
        open_the_pause_menu(sess)
        sess.console.run(60)
        image = sess.image()
        tap(sess, "b")
        sess.until("the map", lambda: not sess.byte("menu_open"), 300)
        sess.console.run(60)
        return image

    from_the_grass = menu()
    step(sess, "left")
    sess.run(20)
    before = sess.image()
    assert window(sess)
    assert fifteen_bits(menu()) == fifteen_bits(from_the_grass)
    assert window(sess)
    assert fifteen_bits(sess.image()) == fifteen_bits(before)
