"""`[graphics] hud`: a common event's picture the player has to read all the
time, a health in a corner, is kept a sprite palette on every map, and goes
up one picture at a time. On the infirmary, map 870, whose ten patients
take the eight: until 2026-12-24 nothing was drawn there, as Ib's rose on 88
of its 146 maps. The task `ib-the-rose-in-the-corner-shows-on-58-maps` in
the-advocate-work.

The Pulse, common event 870, shows `Heart3`, `Heart2` and `Heart1`, ours,
all under number 5 and each in colours of its own, as the healer on the
hero's right counts down.
"""

from rm2k_snes_harness import golden

from arrival import guided
from play import open_the_pause_menu

INFIRMARY = 870
PULSE_SHOWN = 2801
# The heart is 24x38 on the console: 3 cells by 5, and nothing else goes up.
HEART_TILES = 3 * 5


def taken(sess, pulse):
    """Asks the healer, and waits until the heart of `pulse` is up."""
    sess.console.hold()
    for frame in range(120):
        sess.advance(*(("a",) if frame % 12 == 0 else ()))
        if sess.variable(PULSE_SHOWN) == pulse:
            break
    else:
        raise AssertionError("the healer did not take the pulse")
    sess.until("the heart up", lambda: left(sess) == 0, 10)
    for _ in range(4):
        sess.advance()


def left(sess):
    """The bytes of the set still to go up."""
    return int.from_bytes(sess.console.ram(sess._ram("PICC_LEFT"), 2), "little")


def part(sess):
    """The first tile of the picture in VRAM, in its set."""
    return int.from_bytes(sess.console.ram(sess._ram("PICC_PART"), 2), "little")


def test_each_heart_goes_up_when_it_is_shown(core):
    sess = guided(core, "Infirmary", INFIRMARY)
    parts = []
    for pulse in (3, 2, 1):
        taken(sess, pulse)
        parts.append(part(sess))
        golden("hud-%d" % pulse, sess.image(), core)
    assert sorted(parts) == [0, HEART_TILES, 2 * HEART_TILES], (
        "the hearts take %s, and each should have its own %d tiles"
        % (parts, HEART_TILES))


def test_the_heart_is_back_after_the_menu(core):
    """The menu writes over the sprites' tiles: the one that was up goes up
    again, and not the first of its set."""
    sess = guided(core, "Infirmary", INFIRMARY)
    taken(sess, 3)
    taken(sess, 2)
    open_the_pause_menu(sess)
    sess.choose("b")
    sess.until("back on the infirmary", sess.has_control, 300)
    sess.console.run(40)
    golden("hud-2", sess.image(), core)
