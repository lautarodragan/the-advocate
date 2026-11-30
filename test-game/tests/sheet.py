"""Which pose a drawn character has, against the one RM2k cuts from its
CharSet.

The oracle is the sheet itself: the test game's PNG, with the 24x32 cell
RM2k draws for (index, direction, column). What is compared is **the
silhouette** —which pixels are transparent— and not the colours, which
Adeleine quantizes and a crowd lends between characters: two different
characters never have the same silhouette, and a colour is not what these
tests charge for.

What is drawn is read from the OAM the way the PPU reads it: each 32x32
object, its tile with bit 8 from the attributes, from the map's sprite
bank. The 24-wide cell goes centred in the 32. A Blurred Line's
`tests/harness/sheet.py`, until 2026-11-30.
"""

import os

from PIL import Image

from text_block import in_the_rom

GAME = os.path.join(os.path.dirname(__file__), "..")
WIDTH_PX, HEIGHT_PX = 24, 32
# Where the 24-wide cell falls in the 32-wide object.
MARGIN_X = 4


def rm2k_silhouette(name, index, direction, column):
    """The cell RM2k draws, as 32 rows of 32 booleans: opaque or not. The
    transparent one is colour 0 of the PNG's palette."""
    sheet = Image.open(os.path.join(GAME, "CharSet", name + ".png"))
    assert sheet.mode == "P", "%s is not indexed" % name
    x0 = (index % 4) * 3 * WIDTH_PX + column * WIDTH_PX
    y0 = (index // 4) * 4 * HEIGHT_PX + direction * HEIGHT_PX
    cell = sheet.crop((x0, y0, x0 + WIDTH_PX, y0 + HEIGHT_PX))
    pixels = cell.load()
    return [[MARGIN_X <= x < MARGIN_X + WIDTH_PX
             and pixels[x - MARGIN_X, y] != 0 for x in range(32)]
            for y in range(32)]


def _word(rom, address):
    k = in_the_rom(address)
    return rom[k] | (rom[k + 1] << 8)


def drawn_silhouettes(sess):
    """What every 32x32 object on screen shows: a list of (x, y,
    silhouette). It reads the slot the drawn object points at, which
    `build_oam` may take from elsewhere than the row's —the turn slot, a
    cache's slot—."""
    oam = sess.console.ram(sess.symbol("oam") & 0x1FFFF, 512)
    high = sess.console.ram(sess.symbol("oam_high") & 0x1FFFF, 32)
    with open(sess.cartridge.rom, "rb") as file:
        rom = file.read()
    base = _word(rom, sess.symbol("map_table")
                 + sess.word("map_current") * sess.symbol("MAP_STRIDE")
                 + sess.symbol("M_VRAM_SPRITE"))
    vram = sess.console.vram(0, 0x8000)
    result = []
    for k in range(128):
        x, y, tile, attr = oam[k * 4:k * 4 + 4]
        big = (high[k // 4] >> (k % 4 * 2 + 1)) & 1
        if not big or y >= 224:
            continue
        first = tile | ((attr & 1) << 8)
        image = [[False] * 32 for _ in range(32)]
        for ty in range(4):
            for tx in range(4):
                word = base + (first + ty * 16 + tx) * 16
                cell = vram[word:word + 16]
                for row in range(8):
                    planes = cell[row] | cell[8 + row]
                    for column in range(8):
                        image[ty * 8 + row][tx * 8 + column] = bool(
                            planes & (0x8080 >> column))
        result.append((x, y, image))
    return result


def distinct(one, other):
    """How many pixels differ between two silhouettes."""
    return sum(a != b for fa, fb in zip(one, other) for a, b in zip(fa, fb))


def shows(sess, graphic, direction, column=1):
    """Where on screen some object shows that cell of that graphic."""
    cell = rm2k_silhouette(*graphic, direction, column)
    return [(x, y) for x, y, image in drawn_silhouettes(sess)
            if distinct(image, cell) == 0]
