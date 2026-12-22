"""The rain falls in front of the characters, and gives way to them.

RM2k draws the weather over the events. Here a drop is two 8x8 objects of the
128 the console has, and until 2026-12-21 they went last in the OAM: behind
every character, and the first to be left out of a full screen. They still
go last there, so that what a full screen loses is drops and never a piece of
somebody; but the PPU is told to take the first drop for the object in front
of all —its priority rotation—: see `rain_oam` in the runtime's rain.s.

The pen, map 720: two fences of twelve events drawn with a tile, 96 objects,
the hero between them and the heaviest rain, which alone asks for some
eighty. After three seconds a clock starts, and RM2k draws it over the
weather: while there is one, the drops go behind everything.
"""

from rm2k_snes_harness import golden

from arrival import at, guided

PEN = 720
WET, TIMED = 3060, 3061
# Four objects a tile, and the hero.
CHARACTERS = 2 * 12 * 4 + 1
OBJECTS = 128


def characters(sess, first=0):
    """The hero's and the fences' objects as the OAM has them from entry
    `first`: X, Y, tile and attributes of each."""
    oam = sess.console.ram(sess.symbol("oam"), 4 * OBJECTS)
    return bytes(oam[4 * first:4 * (first + CHARACTERS)])


def test_the_rain_is_in_front_and_leaves_every_character_in(core):
    sess = guided(core, "Pen", PEN)
    sess.until("it rains", lambda: sess.switch(WET), 60)
    at(sess, 40)
    whole = characters(sess)
    assert all(248 != y for y in whole[1::4]), "a character has no object"
    full = 0
    while sess.tick < 120:
        sess.advance(draw=sess.tick + 1 == 120)
        assert characters(sess) == whole, (
            "a character lost an object on tick %d" % sess.tick)
        full += sess.word("oam_slot") == OBJECTS
        assert sess.byte("OAM_FIRST") == 2 * CHARACTERS, (
            "the first drop is not the object in front on tick %d" % sess.tick)
    assert full, "the rain never filled the OAM, so nothing had to give"
    golden("rain-in-front", sess.image(), core)


def test_the_rain_goes_behind_with_a_clock_on_screen(core):
    sess = guided(core, "Pen", PEN)
    sess.until("the clock starts", lambda: sess.switch(TIMED), 400)
    sess.run(20)
    assert sess.word("OAM_FRONT"), "the clock draws nothing"
    assert sess.byte("OAM_FIRST") == 0
    golden("rain-behind-a-clock", sess.image(), core)
