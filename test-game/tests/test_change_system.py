"""`ChangeSystemGraphics`: the message window, from then on, with another
System.

The dressing room, map 22, from the guide: a wardrobe that shows a box with
the System the game starts with, changes it for `Dusk` —`System/Dusk.png`,
the same System with a flat background and its frame, cursor and arrows
recoloured, its text's rows untouched— and shows another; then a choice
with the window and one without it, a box without it, and whether to keep
dusk and save, or change back. What has to change is the background, the
frame, the arrow and the bar.

**The first box is the System's, pixel for pixel, as any other box**: the
text takes the same palette entries in both Systems —see `text_rows` in
the screens stage—, so carrying two costs the first none. With a System
whose text splits the rows differently the converter refuses, and says so.

**Only the message window follows the change**: the menu, the slots, the
battle and the title keep the starting System, and this does not look at
them.

The System travels in the save, as in RM2k: keeping dusk saves, and after
the reset the window is dusk's.

A cartridge without the dressing room carries one System, and the runtime
leaves out what reads the window through `window_systems`: `test-vblank`
is one. These were A Blurred Line's `test_change_system_golden.py`, over
made-up pages on a cartridge of their own, `test-change-system`, until
2026-11-29.

What **nobody** checks, which A Blurred Line's `UNTESTED.md` said until
then:

* the change with a big picture at the top —the upload waits for it to go
  down; see `flush_video`—, nor with the window open at that moment —a
  parallel page's—: the upload writes the window's cells as the ROM has
  them, palette 0, so a face up then would lose its colours until the next
  box;
* the window with a background in the middle and at the top with another
  System: the wardrobe's goes at the bottom —the one of each place is the
  same window with another piece of HDMA—;
* a `ChangeSystemGraphics` in a troop page, which runs in battle;
* the Game Over and End Game after changing: they end in `reset`, which
  goes back to the starting System.

The games that change it —Desert Nightmare, Sunset Over Imdahl, Vampires
Dawn— cover it by being played.
"""

import pytest

from rm2k_snes_harness import BSNES, MESSAGE_SHOWN, SNES9X, core_name, golden
from rm2k_snes_harness.retro import fifteen_bits

from play import boot, choose, forget_saves, go_to, load, playing, walk_and_talk


def shown(sess, limit=600):
    sess.until("a box up", lambda: sess.byte("msg_open")
               and sess.byte("msg_state") == MESSAGE_SHOWN
               and not sess.byte("msg_upload"), limit)
    sess.run(30)


def choice_up(sess, limit=600):
    sess.until("a choice up", lambda: sess.byte("pick_active")
               and sess.box_up(), limit)
    sess.run(30)


def at_the_wardrobe(core):
    sess = boot(core)
    go_to(sess, "Dressing room")
    sess.until("control in the dressing room", sess.has_control, 600)
    walk_and_talk(sess, "up")
    return sess


def after_the_change(core):
    """The second box, with dusk, up."""
    sess = at_the_wardrobe(core)
    shown(sess)
    sess.press("a")
    shown(sess)
    return sess


def test_in_both_cores():
    """Dusk's window in snes9x and in bsnes: what the change uploads and
    what it copies —`WINDOW_NOW`— cannot depend on the RAM each one starts
    with."""
    one = fifteen_bits(after_the_change(SNES9X).image())
    other = fifteen_bits(after_the_change(BSNES).image())
    assert one == other, (
        "snes9x and bsnes draw dusk's window differently: the ROM reads "
        "memory nobody initialised")


def test_the_window_changes_system(core):
    """The first box with the System, A, and the second with dusk's frame
    and background; then dusk's bar under the first option, with the window
    and without it, and its arrow over the map: all of it from the new
    System's pointers, not from the starting window's labels."""
    sess = at_the_wardrobe(core)
    shown(sess)
    assert sess.byte("WINDOW_SYSTEM") == 0
    golden("system-before", sess.image(), core)
    sess.press("a")
    shown(sess)
    assert sess.byte("WINDOW_SYSTEM") == 1, "the page did not change the System"
    golden("system-after", sess.image(), core)
    sess.press("a")
    for name in ("system-bar", "system-bar-no-background"):
        choice_up(sess)
        golden(name, sess.image(), core)
        choose(sess, 0)
    shown(sess)
    golden("system-arrow-no-background", sess.image(), core)


def test_the_system_travels_in_the_save(core):
    """Kept and saved with dusk, it comes back with dusk: the number, and
    the copy of its pointers that everything the window draws reads, which
    the map load redoes —`window_select`—."""
    if core_name(core) == "bsnes":
        pytest.skip("bsnes keeps the SRAM between tests and does not let it be cleared")
    sess = after_the_change(core)
    try:
        sess.press("a")
        for _ in range(2):
            choose(sess, 0)
        shown(sess)
        sess.press("a")
        choose(sess, 0)
        sess.screen_up()
        sess.choose()
        assert sess.byte("WINDOW_SYSTEM") == 1
        before = sess.console.ram(sess.symbol("WINDOW_NOW") & 0x1FFFF,
                                  sess.symbol("WINDOW_SYSTEM_BYTES"))
        load(sess, 0)
        assert sess.map_() == 22, "the save did not come back"
        assert sess.byte("WINDOW_SYSTEM") == 1, (
            "the System did not travel in the save")
        assert sess.console.ram(sess.symbol("WINDOW_NOW") & 0x1FFFF,
                                sess.symbol("WINDOW_SYSTEM_BYTES")) == before, (
            "the number came back but the window is read from another System")
    finally:
        forget_saves(sess)


def test_a_face_right_after_the_change(core):
    """The case `face-after-a-system`: a change to dusk and, right after
    it, a box with Actor1's face; then the starting System back and
    another box with the same face. The face in its own colours in both,
    palette 1, and not in the window's.

    The System goes up in a vblank of its own, and its tilemap is the
    ROM's cells, palette 0, over the face's. Until 2026-12-04 it waited for
    the first vblank without a box's line, after the box's face had gone to
    palette 1 with its lines, and the face came out in the window's
    colours: Asgar's on Vampires Dawn's graveyard, where a page changes the
    System right before his box. Seen red before the fix in both boxes,
    `MSG_FACE_SHOWN` at 0 with a face up."""
    sess = playing(core, "face-after-a-system")
    for name, system in (("system-face-after", 1), ("system-face-back", 0)):
        shown(sess)
        assert sess.byte("WINDOW_SYSTEM") == system, sess.byte("WINDOW_SYSTEM")
        assert sess.byte("MSG_FACE_DRAW") == 1, "the box has no face"
        assert sess.byte("MSG_FACE_SHOWN") == 1, (
            "the box has its face and the window's cells say palette 0: the "
            "System's upload wrote them after the face's step")
        golden(name, sess.image(), core)
        sess.press("a")
    sess.until("the case over", sess.has_control, 300)
