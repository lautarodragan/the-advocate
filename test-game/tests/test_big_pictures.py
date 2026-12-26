"""The big pictures of `ShowPicture` —the ones that cover the screen—, on BG1
switched to mode 1 while they are shown: the zoom to nothing, a picture
taller than the screen scrolled, the tone rising from black, the waves, and
the map left as it was after one. See `big_picture.s` and
`big_picture_zoom.s` in the runtime.

The cases are the gallery's (map 30) and, for the return, the yard's (map
29): each a page of its director, chosen on the meadow's board. The
pictures are ours, drawn by a script —`AUTHORS.md`—. They came from A
Blurred Line's `tests/rpgmaker/test_big_pictures_golden.py`, in the ports,
on 2026-11-30, where the same commands ran on that game's photos, its
instructions and its ending; their ticks, counted from the arrival here,
land on the same moments.
"""

import math

import pytest

from rm2k_snes_harness import golden, retro

from arrival import YARD, arrived, at

GALLERY = 30

# `name` —that of its case and of its goldens— and the ticks.
SCENES = (
    # A noisy landscape, every 8x8 cell its own, zoomed to nothing: the last
    # tick still in mode 1, the first in mode 7 —whose texture names 256
    # tiles, so the converter merges them—, halfway and almost at zero.
    ("big-picture-zoom", (90, 91, 150, 205)),
    # A picture taller than the screen, moved up 100 pixels: still, halfway
    # and at the top.
    ("big-picture-scroll", (5, 300, 480)),
    # Over a black tint, a sunrise whose tone rises from black, stays and
    # goes down again.
    ("big-picture-dawn", (60, 300, 450)),
    # The waves at 6 going down to 1, with a box over them, and the second
    # one, saturated and with waves at 8, with the box already closed.
    ("big-picture-waves", (10, 40, 180)),
    # A cable car shown half off the left edge at transparency 100, which
    # slides to the middle as it appears, in five seconds —300 frames, past
    # a byte: the ramp steps every second frame—, and out to the right as
    # it goes, in two: a third of the way in, two thirds, arrived, and
    # halfway out. Vampires Dawn's portraits do it, and until 2026-12-07 a
    # big picture did not move sideways and the move was left out, its fade
    # with it: the screen stayed black.
    ("big-picture-slide", (100, 200, 310, 370)),
)


@pytest.mark.parametrize("name,ticks", SCENES, ids=[case[0] for case in SCENES])
def test_scene(core, name, ticks):
    sess = arrived(core, name, GALLERY)
    for tick in ticks:
        at(sess, tick)
        golden("%s-%d" % (name, tick), sess.image(), core)


# The lines of the wave's table, and a turn of its phase.
WAVE_LINES, WAVE_TURN = 224, 256


def wave_table(sess):
    """The table of the wave the last tick wrote, and the one the strength,
    the phase and the slide it was written with ask for, line by line:
    `Bitmap::WaverBlit`'s sine, on RM2k's lines."""
    strength, phase, x = (sess.byte("BIG_WAVE"), sess.byte("BIG_PHASE"),
                          sess.word("BIG_X"))
    which = "BIG_WAVE_B" if sess.byte("BIG_FLAGS") & sess.symbol("BIG_B") else "BIG_WAVE_A"
    has = bytes(sess.console.ram(sess._ram(which), 2 * (1 + WAVE_LINES) + 1))
    depth = round(4 * strength * 4 / 5 * 256 / 127)
    asks = bytearray()
    for y in range(WAVE_LINES):
        if y % 112 == 0:
            asks.append(0x80 | 112)
        turn = (phase + 8 * (y + y // 14)) % WAVE_TURN
        height = round(127 * abs(math.sin(2 * math.pi * turn / WAVE_TURN)))
        moved = height * depth >> 8
        asks += ((x + (moved if turn >= 128 else -moved)) & 0xFFFF).to_bytes(2, "little")
    asks.append(0)
    return has, bytes(asks), (strength, phase, x)


def waves_as_asked(core, waves):
    """The table of the wave at each `(strength, phase, x)` of `waves`, a tick
    each, written over the second picture of `big-picture-waves`, which is up
    for sixty and nothing moves."""
    sess = arrived(core, "big-picture-waves", GALLERY)
    at(sess, 90)
    sess.until("the second picture", lambda: big_up(sess) and sess.byte("BIG_WAVE") == 8
               and sess.byte("BIG_SAT") == 200, 200)
    sess.advance()
    seen = set()
    for strength, phase, x in waves:
        sess.put_byte("BIG_WAVE", strength)
        sess.put_byte("BIG_PHASE", phase)
        sess.put_word("BIG_X", x)
        sess.advance()
        assert big_up(sess), "the picture went"
        has, asks, state = wave_table(sess)
        seen.add(state)
        assert has == asks, "strength %d, phase %d, slid %d" % state
    assert len(seen) == len(waves)


def test_the_wave_s_table(core):
    """The table of scrolls the HDMA reads, whole, at each strength RM2k has,
    from four phases and slid to four places: the goldens see a line's scroll
    only where the picture has something to tell it by. Written on 2026-12-26,
    when the table began to be copied from its 32 values, and green with the
    one before, which worked out each line."""
    waves_as_asked(core, [(strength, (8 * (5 * strength + k * 9)) % 256, x)
                          for strength in range(1, 11)
                          for k, x in enumerate((0, 37, -256, 256))])


def test_the_music_does_not_touch_the_zoom(core):
    """The same zoom with a song at volume 60 that fades out meanwhile:
    `irq_music` scales each volume with the PPU's multiplier, which in mode
    7 is the matrix the screen is being drawn with, and it lands mid-frame.
    While there is mode 7 it multiplies by hand —`mpym`, in `music.s`—, so
    the screen has to be **the same** as without music, pixel by pixel.

    One case after the other, not side by side: a core is one console per
    process (`retro.py`). In A Blurred Line it was seen red with `mpym`
    always using the PPU: it differed from tick 100."""
    ticks = (100, 150, 190)
    without = screens(arrived(core, "big-picture-zoom", GALLERY), ticks)
    with_music = screens(arrived(core, "big-picture-zoom-music", GALLERY), ticks)
    for tick in ticks:
        assert without[tick] == with_music[tick], (
            "the zoom with music differs at tick %d" % tick)


def screens(sess, ticks):
    """The screen at each of `ticks`, asserting the zoom is in mode 7 there."""
    out = {}
    for tick in ticks:
        at(sess, tick)
        assert sess.byte("BIG_FLAGS") & sess.symbol("BIG_M7"), (
            "the zoom is not in mode 7 at tick %d" % tick)
        out[tick] = sess.image().tobytes()
    return out


def test_returning_from_the_picture_leaves_the_map_the_same(core):
    """A big picture shown and erased over the yard, with the walker in
    view and the flowers of the layer above: the map has to be left **the
    same pixel by pixel**, at 15 bits, as the same case without the picture
    on the same tick —`big-picture-return-without`—. What the layer stepped
    on —the map's and the sprites' tiles, the two tilemaps, the window's,
    the palettes, the mode— is restored by the same load as the return from
    battle.

    In A Blurred Line it was seen red by taking `fill_window` out of
    `big_back_far`, in `picture.s`: the tilemaps of the background and of
    the layer above stayed as the picture left them.
    """
    sess = arrived(core, "big-picture-return-without", YARD)
    at(sess, 240)
    without = retro.fifteen_bits(sess.image())
    sess = arrived(core, "big-picture-return", YARD)
    shown = False
    for tick in range(240):
        at(sess, tick)
        shown = shown or bool(sess.byte("BIG_FLAGS") & sess.symbol("BIG_ON"))
    assert shown, "the picture was never up: the case does not measure the return"
    at(sess, 240)
    assert not sess.byte("BIG_FLAGS") & sess.symbol("BIG_ON")
    distinct = sum(1 for a, b in zip(without, retro.fifteen_bits(sess.image()))
                   if a != b)
    assert distinct == 0, (
        "the map came back from the picture with %d different pixels" % distinct)
    golden("big-picture-return", sess.image(), core)


CLEARING, NOTICEBOARD, ROSTRUM = 4, 440, 480


def big_up(sess):
    return bool(sess.byte("BIG_FLAGS") & sess.symbol("BIG_ON"))


def test_one_of_a_common_event_something_starts(core):
    """`handbill`: the case turns on 2681, which common event 501, the
    Handbill, waits for: its big picture is the cartridge's, and is shown on
    the clearing, whose own pages show none."""
    sess = arrived(core, "handbill", CLEARING)
    sess.until("the handbill up", lambda: big_up(sess), 120)
    for _ in range(10):
        sess.advance()
    golden("handbill", sess.image(), core)
    sess.until("the handbill over", lambda: not sess.switch(2681), 200)


def test_one_of_a_common_event_only_called(core):
    """`notices`: nothing turns on 2682 or 2683, which the automatic common
    events 502 and 504, the Placard and the Ticket, wait for. But the
    noticeboard's page calls 503, which calls both, so they run all the
    same: the cartridge carries what they show, a big picture and a set with
    a small one.

    Seen red, neither shown, with only their switches asked: `never_run` in
    rm2k-snes-convert's `switches.rs`."""
    sess = arrived(core, "notices", NOTICEBOARD)
    sess.until("the placard up", lambda: big_up(sess), 120)
    for _ in range(10):
        sess.advance()
    golden("placard", sess.image(), core)
    sess.until("the placard down", lambda: not big_up(sess), 200)
    none = sess.symbol("PIC_NONE")
    sess.until("the ticket's set going up",
               lambda: sess.console.ram(sess._ram("PICC_SET"), 1)[0] != none, 120)
    for _ in range(10):
        sess.advance()
    golden("ticket", sess.image(), core)


def test_one_two_calls_deep(core):
    """`rostrum`: the rostrum's page calls common event 540, the Crier, which
    shows nothing and calls the two that do: 541, the Proclamation, a big
    picture, and 542, the Leaflet, a small one. All of them are only called,
    so the pictures are the map's, and the page pastes the bodies that show
    them and the one on the way. The Proclamation's number is its own: every
    common event's body can show what an automatic one shows big, and the
    Placard shows the same file under number 1.

    Until 2026-12-19 the page called the Crier's shared body, which called
    the cartridge's other two, compiled without a map: they waited and showed
    nothing. Seen red with those tools, the proclamation never up."""
    sess = arrived(core, "rostrum", ROSTRUM)
    sess.until("the proclamation up", lambda: big_up(sess), 120)
    for _ in range(10):
        sess.advance()
    golden("proclamation", sess.image(), core)
    sess.until("the proclamation down", lambda: not big_up(sess), 200)
    for _ in range(30):
        sess.advance()
    golden("leaflet", sess.image(), core)


def test_a_chain_deeper_than_the_pasting(core):
    """`rostrum`, after the Crier: common events 543 to 548, the Rounds, each
    add one to variable 2990, show a digit and call the next. They are pasted
    `CALL_MAX` levels, four, and from there they are calls to their shared
    bodies, so all six run; until 2026-12-19 the fifth was skipped. Seen red
    with those tools, the variable at four.

    One that calls itself goes the same way, and is the crate's test and not
    this game's: a loop of calls has no depth, and with one in the cartridge
    the copies of the Postcard are not shared, `test_shared_copies.py`."""
    sess = arrived(core, "rostrum", ROSTRUM)
    sess.until("the first round", lambda: sess.variable(2990) == 1, 900)
    for _ in range(6):
        sess.advance()
    golden("rounds", sess.image(), core)
    sess.until("the sixth round", lambda: sess.variable(2990) == 6, 900)
    sess.until("the page over", lambda: not sess.byte("ev_active"), 200)
    assert sess.variable(2990) == 6
    assert sess.byte("call_depth") == 0
