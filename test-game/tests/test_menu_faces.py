"""Every face the pause menu and the slot screen show, however many actors
can join.

Until 2026-12-14 the slot screen and the pause menu shared one bank of
tiles that held a face for every actor who could ever join the party, and
when they did not fit the converter left the last actors' out: they showed
without one. Vampires Dawn lost its story's Valnar, the boy and Alaine, and
Dooms 2 its Junes. Since then each screen uploads the faces it shows when
it opens, each to a face slot of its own —`face_show` in
`runtime/slots.s`—, and no face is left out (taro's, the task
`vampires-dawn-two-faces-are-missing-from-the-menu`).

The ten actors past Rook —Ada to Jo, 18 to 27— each have a face of
`Actor1`'s, and with Wren and Bartholomew they are twelve faces, more than
the old bank held. `faces-everyone` adds them all and leaves Gil, Hal, Ivy
and Jo in the party, the last four: the menu shows their faces, the fourth
past the scroll. `faces-saved` saves three parties of three into the first
three slots —Ada, Bo and Cy; Ada, Dee and Eli; Fay, Ada and Bo—, six
different faces, as many as the release cartridge's slot screen has face
slots, and opens the slot screen once more: every face shows.

Seen red with the tools before the change: the menu drew the four rows
without faces —the old bank kept Ada's to Dee's—, and the slot screen
Eli's and Fay's without theirs.

And the face an actor carries, which `ChangeActorFace` changes since
2026-12-14 —`runtime/actor_faces.s`, the task
`changeactorface-changes-the-face-the-menu-and-slots-show`—: the menu
shows it, and the slot screen the one in the save.
"""

import pytest

from rm2k_snes_harness import core_name

from play import (INSIST, TITLE_HEADROOM, cursor_to, forget_saves, load, open_the_pause_menu,
                  playing, screen_opened, tap)
from screens import compare, press

EQUIP = 2


def test_the_menu_shows_the_last_actors_faces(core):
    """Gil, Hal and Ivy with their faces, and Jo's past the scroll."""
    sess = playing(core, "faces-everyone")
    sess.until_control()
    open_the_pause_menu(sess)
    compare(sess, "menu-faces-everyone", core, "the menu with the last four actors")
    cursor_to(sess, EQUIP, "pause menu")
    press(sess, "a", TITLE_HEADROOM)
    press(sess, "up")                   # Jo, a row scrolled
    compare(sess, "menu-faces-everyone-scrolled", core, "Jo's row, scrolled")


def saving_menu(sess):
    """Waits for the slot screen `OpenSaveMenu` opens, in frames: inside
    the page there are no ticks."""
    for _ in range(INSIST * 60):
        if screen_opened(sess, 1):
            break
    sess.screen_up()


def closed(sess):
    """Frames until the slot screen is gone."""
    for _ in range(INSIST * 60):
        if not sess.byte("menu_open"):
            return
        sess.console.run(1)
    raise AssertionError("the slot screen did not close")


def test_the_slot_screen_shows_six_faces(core):
    if core_name(core) == "bsnes":
        # As in `test_save.py`: bsnes keeps the SRAM between tests and does
        # not let it be cleared.
        pytest.skip("bsnes keeps the SRAM between tests and does not let it be cleared")
    sess = playing(core, "faces-saved")
    try:
        for slot in range(3):
            saving_menu(sess)
            cursor_to(sess, slot, "slot screen")
            tap(sess, "a")
            closed(sess)
        saving_menu(sess)
        cursor_to(sess, 3, "slot screen")
        compare(sess, "slots-faces-saved", core, "three saves, six faces")
        tap(sess, "b")
        sess.until_control()
    finally:
        forget_saves(sess)


def test_a_changed_face_shows_and_is_saved(core):
    """`actor-face-changed` leaves Ada and Bo in the party, gives Ada face 12 of
    `Actor1` with `ChangeActorFace` —one no actor has in the database, so
    the cartridge carries it only for the command— and saves into the first
    slot: the slot screen shows the new face on the save, the pause menu
    shows it, and it survives a reset and a load. Seen red with the tools
    before the change, when `ChangeActorFace` compiled to nothing: Ada kept
    her database face, 0, everywhere."""
    if core_name(core) == "bsnes":
        pytest.skip("bsnes keeps the SRAM between tests and does not let it be cleared")
    sess = playing(core, "actor-face-changed")
    try:
        saving_menu(sess)
        cursor_to(sess, 0, "slot screen")
        tap(sess, "a")
        closed(sess)
        saving_menu(sess)
        compare(sess, "slots-actor-face-changed", core, "the save with Ada's new face")
        tap(sess, "b")
        sess.until_control()
        open_the_pause_menu(sess)
        compare(sess, "menu-actor-face-changed", core, "Ada's new face on the menu")
        load(sess, 0)
        open_the_pause_menu(sess)
        compare(sess, "menu-actor-face-changed", core, "and after loading the save")
    finally:
        forget_saves(sess)
