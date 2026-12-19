"""The map comes back whole: after a picture over the screen and after a
battle every character is itself from the first frame that is lit.

Both take the sprites' part of VRAM, and what comes back from the cartridge
has each character as its page draws it when the map loads. Until 2026-12-19
the poses they had went up after, with the screen on, five a frame: the map
came back with its people as they were not, or as holes, and they came in over
the frames after —after a battle, only once the way up from black had ended—.
RM2k draws everyone in every frame. See `poses_back` in the runtime's oam.s.

The courtyard, map 640, has fourteen ushers with a sprite slot each, whom the
Call, on the hero's left, turns around with routes, twelve at a time, as many
as route slots there are. The grandstand, map 641, is the same with thirty-two
onlookers more, each a drawing of its own: more than the sprites' VRAM holds,
so there the characters take the slots of a cache as they are drawn
—`cache_slots.s`—, and the furthest wait for one. Who waits has to be who
waited, too.

On both, the Photographer, on the right, shows the Curtain over the screen and
takes it down, and the Challenger, in front, starts a battle; each turns to the
hero first, and goes on turned after. And the Marker steps in place, with the
drawing of a page the Call brings.

**Each frame is looked at whole**, a frame and not a tick at a time. Nobody but
the Marker moves, so what is lit has to be the screen of before, darkened: each
colour of then is one colour now, which a character drawn as something else
breaks, whatever the brightness and however the core darkens it. At full
brightness it has to be the same pixel by pixel. The Marker is looked at apart:
one of the drawings it goes through.

And the menu's items, skills and equipment take that VRAM too, and with it the
small pictures of a common event, which go up by sets —`picture_common.s`—: the
Snapshot's, `snapshot` in the tester, on the clearing.
"""

import pytest

from rm2k_snes_harness import retro

from arrival import arrived
from battle import Fight, until_the_battle
from play import TITLE_HEADROOM, boot, go_to, open_the_pause_menu
from screens import press as press_on_a_screen

PLACES = {"Courtyard": 640, "Grandstand": 641}
RELIEVED = 2910
# The Marker's cell, and what of the screen its drawing takes: 24x32 from eight
# pixels left of the cell and sixteen above it.
MARKER = (10, 9)
W, H = 256, 224
# The frames looked at from the first one lit: past the way up from black, some
# thirty, and what the ushers took to come in.
FRAMES = 60


def arrive(core, place):
    sess = boot(core)
    go_to(sess, place)
    sess.until("control", lambda: sess.map_() == PLACES[place] and sess.has_control(), 600)
    # The Call: every usher turned, and the Marker's other page.
    press(sess, "left")
    sess.until("control", sess.has_control, 600)
    assert sess.switch(RELIEVED)
    sess.run(90)
    return sess


def press(sess, side):
    """A on who stands at `side`, until its page starts."""
    sess.run(4, holding=(side,))
    for _ in range(6):
        sess.console.hold("a")
        sess.console.run(4)
        sess.console.hold()
        for _ in range(6):
            if sess.running_a_page() or sess.byte("menu_open"):
                return
            sess.console.run(1)
    raise AssertionError("A to the %s did nothing" % side)


def marker_box(sess):
    """The Marker's drawing on the screen: left, top, right, bottom."""
    x = MARKER[0] * 16 - 4 - sess.word("screen_x")
    y = MARKER[1] * 16 - 16 - sess.word("scroll_y")
    return x, y, x + 24, y + 32


def screen(sess, box):
    """The screen at 15 bits without the Marker, and the Marker."""
    image = sess.image().convert("RGB")
    marker = list(retro.fifteen_bits(image.crop(box)))
    image.paste((0, 0, 0), box)
    return list(retro.fifteen_bits(image)), marker


def shades(before, now):
    """How many pixels of `now` are not `before` darkened: those of a colour
    that elsewhere became another one."""
    became = {}
    for pair in zip(before, now):
        became.setdefault(pair[0], {}).setdefault(pair[1], 0)
        became[pair[0]][pair[1]] += 1
    return sum(sum(n.values()) - max(n.values()) for n in became.values())


def watch(sess, before, steps, box):
    """`FRAMES` frames from the first one lit, all of them the map whole."""
    black = [(0, 0, 0)] * (W * H)
    # What takes the screen goes first, down to black.
    for dark in (True, False):
        for _ in range(900):
            now, _ = screen(sess, box)
            if (now == black) == dark:
                break
            sess.console.run(1)
        else:
            raise AssertionError("the screen did not %s" % (
                "go black" if dark else "come back"))
    wrong = {}
    whole = 0
    for frame in range(FRAMES):
        now, marker = screen(sess, box)
        missing = shades(before, now)
        if missing:
            wrong[frame] = missing
        if now == before:
            whole += 1
            if steps and marker not in steps:
                wrong[frame] = "the Marker"
        sess.console.run(1)
    assert not wrong, (
        "the map came back in pieces: pixels that are not the map's, by the frame "
        "from the first one lit: %s" % wrong)
    assert whole, "the map did not come back to full brightness in %d frames" % FRAMES


def out_of(sess, fight):
    """A until the battle ends: `Fight.close` waits for the map to run again,
    with its way up from black already over."""
    for _ in range(200):
        if not fight.is_open():
            return
        fight.play_frames()
    raise AssertionError("the battle did not close")


def looked_at(sess, box):
    """The screen a page finds, and every drawing the Marker steps through."""
    steps = []
    for _ in range(100):
        _, marker = screen(sess, box)
        if marker not in steps:
            steps.append(marker)
        sess.run(1)
    assert len(steps) == 3, "the Marker has %d drawings, and steps through 3" % len(steps)
    return steps


def turned(sess, box):
    """The screen with who was talked to already turned to the hero: their page
    waits three tenths of a second first, some eighteen frames."""
    sess.console.run(8)
    return screen(sess, box)[0]


def who_waits(sess, place):
    """On the grandstand, that somebody does: else it is the courtyard."""
    sym = sess.cartridge.symbols
    cached = sess.byte("SHARE_N") == 0x80
    assert cached == (place == "Grandstand"), "the map's sprites are not what it is for"
    if cached:
        slots = sess.byte("CACHE_N")
        keys = sess.console.ram(sym["CACHE_KEY"] & 0x1FFFF, slots)
        assert 0xFF not in keys, "a slot is free: nobody waits"


@pytest.mark.parametrize("place", PLACES)
def test_after_a_picture_over_the_screen(core, place):
    sess = arrive(core, place)
    who_waits(sess, place)
    box = marker_box(sess)
    steps = looked_at(sess, box)
    press(sess, "right")
    before = turned(sess, box)
    for _ in range(60):
        if sess.byte("BIG_FLAGS") & sess.symbol("BIG_ON"):
            break
        sess.console.run(1)
    else:
        raise AssertionError("the Curtain did not come down")
    for _ in range(120):
        if not sess.byte("BIG_FLAGS") & sess.symbol("BIG_ON"):
            break
        sess.console.run(1)
    else:
        raise AssertionError("the Curtain did not go up")
    watch(sess, before, steps, box)


@pytest.mark.parametrize("place", PLACES)
def test_after_a_battle(core, place):
    sess = arrive(core, place)
    who_waits(sess, place)
    box = marker_box(sess)
    steps = looked_at(sess, box)
    press(sess, "up")
    before = turned(sess, box)
    until_the_battle(sess)
    fight = Fight(sess)
    fight.wait("COMMAND")
    fight.play_out()
    out_of(sess, fight)
    watch(sess, before, steps, box)


def test_a_common_event_s_pictures_after_the_menu(core):
    """`snapshot`: the item turns on a parallel common event that shows two small
    pictures for three seconds; and the items screen over them."""
    sess = arrived(core, "snapshot", 4)
    sess.until("control", sess.has_control, 300)
    open_the_pause_menu(sess)
    press_on_a_screen(sess, "a", TITLE_HEADROOM)
    press_on_a_screen(sess, "down", 10)
    press_on_a_screen(sess, "a", 2)
    sess.until("the Snapshot used", lambda: sess.switch(2601), 300)
    # The first one slides in for eight tenths of a second.
    sess.run(70)
    nobody = (0, 0, 1, 1)
    before, _ = screen(sess, nobody)
    open_the_pause_menu(sess)
    press_on_a_screen(sess, "a", TITLE_HEADROOM)
    press_on_a_screen(sess, "b", TITLE_HEADROOM)
    press_on_a_screen(sess, "b", 0)
    watch(sess, before, None, nobody)
    assert sess.switch(2601), "the Snapshot was over before the screens closed"
