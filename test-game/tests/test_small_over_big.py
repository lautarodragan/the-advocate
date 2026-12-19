"""Small pictures over a big one: the cases `small-over-big` and
`small-over-big-768`, on the meadow.

A big picture is drawn on BG1 in mode 1 with the map hidden —see
`big_picture.s` in the runtime—, and its tiles go where the sprites' are
unless they leave room for them. Since 2026-12-14 **every big picture that
leaves room for them keeps the small pictures over it**: one of up to 512
tiles goes from VRAM word $2000, past the 512 object tiles, and one of 513
to 768 from $1000, past the first 256, with the map's pictures moved down
to them when it loads. Until then only one drawn over its map's still
panorama kept them —Zounds' skill screen—, and Desert Nightmare's town
map, a big picture of about 700 tiles, hid the cursor that marks where the
hero is: see `tasks/desert-nightmare-the-town-map-has-no-cursor.md` in the
tasks repository.

`small-over-big` shows `Digit1` as picture 1, `Curtain` —RM2k's whole
screen of one colour, one tile— as picture 2 and `Digit3` as picture 3:
RM2k draws the higher number over the lower, so the 3 is seen over the
curtain and the 1 is not. The digits are where the case `pictures` shows
them: the meadow's sprite palettes have no room for the same ones
anywhere else. `small-over-big-768` shows `Chart` —a flat tan over
parchment noise, between 513 and 768 tiles on the console— as picture 1
and the 2 over its tan as picture 2. The meadow's pictures start at
object tile 64, and under the chart they are drawn 64 tiles lower, from
where they were moved down to: a move gone wrong draws the hero's tiles
there instead, which the golden would show. That a picture past tile 256
is drawn too is seen on Desert Nightmare's town map, whose cursor is.

**And that they are moved whole is asked of the VRAM**, on snes9x, which
shows it: the tiles under the chart are the ones the map had. Until
2026-12-19 each of the two pieces went down a word late —the PPU gives the
first word after a new address twice, and nobody threw it away—, so every
tile had its rows one lower and, on top, the last ones of the tile before:
the 2 had a dash over it and black specks on its foot. The golden had it
from its first day, since the digit is ten pixels tall and it was looked at
whole; it was seen on Unterwegs in Düsterburg's first screen, whose hero
had a line of dashes every eight on his hair: the task
`unterwegs-in-dusterburg-the-hero-s-face-is-garbage-on-the-first-screen`
in the tasks repository.

`small-over-big-after` shows `Parchment` —the same noise over the whole
screen, more than 768 tiles, a layer that takes the sprites' tiles— as
picture 1 and then the chart in its place, with the 2: the chart's layer
uploads the map's sprite bank again before moving its pictures down.

Seen red with the tools before each change: no digit over the curtain,
then none over the chart, and then none over the chart after the
parchment.
"""

from rm2k_snes_harness import core_name, golden

from play import playing
from text_block import in_the_rom

# The ticks the screen is given to come back on after the load.
SETTLE = 4
# The digits' centres, RM2k's (x, y) on its 320x240, and where they land
# on the console's 256x224; a square around each is looked at.
DIGIT1 = (40 * 256 // 320, 40 * 224 // 240)
DIGIT3 = (64 * 256 // 320, 40 * 224 // 240)
DIGIT2 = (52 * 256 // 320, 40 * 224 // 240)
AROUND = 8
# Where a layer of 513 to 768 tiles puts them, in VRAM words: BIG_LOW_VRAM
# in the runtime's big_picture.s.
LOW_VRAM = 0x1000
# An object tile's words.
TILE = 16
# How long a step of the case is looked for: it waits two seconds.
STEP = 240


def colours(sess, centre):
    """The colours of the screen in a square around `centre`."""
    image = sess.image().convert("RGB")
    pixels = image.load()
    cx, cy = centre
    return {pixels[x, y]
            for x in range(cx - AROUND, cx + AROUND)
            for y in range(cy - AROUND, cy + AROUND)}


def big_up(sess):
    sess.until("the big picture up",
               lambda: sess.byte("BIG_FLAGS") & sess.symbol("BIG_ON"), STEP)
    for _ in range(SETTLE):
        sess.advance()


def test_a_small_picture_of_a_higher_number_is_seen_over_a_big_one(core):
    sess = playing(core, "small-over-big")
    big_up(sess)
    assert len(colours(sess, DIGIT3)) > 1, (
        "picture 3, a digit, is not seen over picture 2, the curtain")
    assert len(colours(sess, DIGIT1)) == 1, (
        "picture 1, a digit, is seen over picture 2, the curtain, which "
        "RM2k draws over it")
    golden("small-over-big", sess.image(), core)
    sess.until("the case over", sess.has_control, 600)


def map_word(sess, field):
    """A word of the map's entry in `map_table`."""
    k = (in_the_rom(sess.symbol("map_table")) + sess.symbol(field)
         + sess.word("map_current") * sess.symbol("MAP_STRIDE"))
    with open(sess.cartridge.rom, "rb") as rom:
        rom.seek(k)
        return int.from_bytes(rom.read(2), "little")


def test_a_small_picture_is_seen_over_a_big_one_of_768_tiles(core):
    sess = playing(core, "small-over-big-768")
    big_up(sess)
    assert len(colours(sess, DIGIT2)) > 1, (
        "picture 2, a digit, is not seen over picture 1, the chart")
    assert sess.word("BIG_TILES") == LOW_VRAM, (
        "the chart's tiles do not go from word $1000: it is not a layer of "
        "513 to 768 tiles")
    golden("small-over-big-768", sess.image(), core)
    # bsnes's libretro core does not show its VRAM.
    if core_name(core) == "snes9x":
        shift = sess.word("BIG_SHIFT")
        assert shift, "the meadow's pictures start at tile 0: nothing moved"
        words = min(map_word(sess, "M_SPRITE_TILES") - shift, 256) * TILE
        moved = sess.console.vram(0, words)
    sess.until("the case over", sess.has_control, 600)
    if core_name(core) == "snes9x":
        # The map is back, and its sprite bank with it: the same tiles,
        # where it has them.
        bank = sess.console.vram(shift * TILE, words)
        wrong = [word for word in range(words) if moved[word] != bank[word]]
        assert not wrong, (
            "%d of the %d words moved down by %d tiles are not the map's, "
            "the first at word %d" % (len(wrong), words, shift, wrong[0]))


def test_a_small_picture_is_seen_over_a_big_one_after_one_that_hid_it(core):
    sess = playing(core, "small-over-big-after")
    big_up(sess)
    assert sess.word("BIG_TILES") == 0, (
        "the parchment's tiles do not go from word 0: it is not a layer "
        "of more than 768 tiles, and takes no sprites")
    sess.until("the chart up in its place",
               lambda: sess.word("BIG_TILES") == LOW_VRAM, STEP)
    for _ in range(SETTLE):
        sess.advance()
    assert len(colours(sess, DIGIT2)) > 1, (
        "picture 2, a digit, is not seen over picture 1, the chart, after "
        "the parchment took the sprites' tiles")
    # The same screen as the chart shown alone.
    golden("small-over-big-768", sess.image(), core)
    sess.until("the case over", sess.has_control, 600)
