"""The pause menu at the camp, with the party and the gold a player has
there: its goldens, the clock it stops, saving from it, the permissions the
night watch takes away, B halfway through a step, the HP an event left, and
End Game.

RM2k's `Scene_Menu` and `Scene_End`. The camp, map 33: Wren and Bartholomew
join when talked to —Wren hands over the Journal, so the menu has its
custom option between Equip and Save—, the barrel below the landing gives
500 G, the night watch on the right asks what is off-limits tonight
—`ChangeSaveAccess`, `ChangeMainMenuAccess`, `ChangeEscapeAccess`—, and the
fire-eater on the left singes the party, 57 HP each.

All in hardware frames: with the menu open `ticks` does not advance.

They came from A Blurred Line's `test_menu_golden.py`'s pause menu and End
Game, `test_menu_drawing.py` and `test_end_game.py`, in the ports, on
2026-11-30, where the party and the gold were written in RAM and the
permissions came from test pages.
"""

import os

import pytest
from PIL import Image

from rm2k_snes_harness import golden
from rm2k_snes_harness.game import current
from rm2k_snes_harness.retro import fifteen_bits

from arrival import guided
from battle import frames_until_back, frames_until_reset, hp
from play import (CAMP_LANDING, boot, MEADOW, START, TITLE_HEADROOM, choose,
                  cursor_to, forget_saves, go_to, load, menu_row,
                  open_the_pause_menu, pass_title, save_at_the_camp, step,
                  tap, talk, the_fire_eater, SMALL_TRICK, with_the_stores)

SETTLE = 40

# The fire-eater's 57 off each: the Hero, at level 1, keeps 1 of his 40
# —one digit: 57 is not lethal, and RM2k's `ChangeHp` leaves 1—, Wren, at
# level 3, 7 of her 64 —two— and Bartholomew, at 12, 155 of his 212
# —three—: the three digits are written right-aligned, so a short number has
# to erase the cells left of it.
SINGED = {1: 1, 11: 7, 12: 155}

# The map whose panorama is in BG3.
DEPOT = 61

# The night watch's options, in order.
SAVING, THE_MENU, RUNNING_AWAY, NOTHING = 0, 1, 2, 3
# Bits of `far_access`: saving, the menu and escaping forbidden, and a menu
# request noted.
NO_SAVE, NO_MENU, NO_ESCAPE, REQUESTED = 0x01, 0x02, 0x04, 0x80


def press(sess, button, frames=SETTLE):
    tap(sess, button)
    sess.console.run(frames)


def the_party(core):
    """At the camp with Wren and Bartholomew joined and the barrel opened:
    the hero stands below the landing, facing it."""
    return with_the_stores(core, campers=True)


def access(sess):
    return sess.console.ram(sess.symbol("far_access") & 0x1FFFF, 1)[0]


def row(sess):
    """The pause menu's cursor: `title_sel`, as the title's and the slot
    screen's."""
    return sess.byte("title_sel")


def ask_the_night_watch(sess, option):
    """From below the landing, right until the night watch, and `option`
    of his question."""
    talk(sess, "right")
    # His question is a box of its own, and the choice the next one.
    sess.until("the box", sess.box_up, 300)
    sess.press("a")
    choose(sess, option)
    sess.until_control()


def back_to_the_landing(sess):
    """From the night watch, back to the landing, facing the save point."""
    sess.walk_until_blocked("left")
    step(sess, "right", 4)
    step(sess, "up")
    sess.walk_until_blocked("right")
    assert sess.cell() == CAMP_LANDING, "the hero is at %s" % (sess.cell(),)


@pytest.fixture
def saving(core):
    """`the_party`, which forgets its saves afterwards."""
    sess = the_party(core)
    try:
        yield sess
    finally:
        forget_saves(sess)


def has_saved_game(sess, slot=0):
    at = (sess.symbol("SRAM_MAGIC") - sess.symbol("SRAM_WINDOW")
          + slot * sess.symbol("SRAM_STRIDE"))
    return sess.console.sram(at, 4) == b"TEST"


def frozen(name):
    return fifteen_bits(Image.open(os.path.join(current().goldens, name + ".png")))


# --- the menu ---------------------------------------------------------------


def test_the_menu_looks_like_its_goldens_and_counts_no_ticks(core):
    """It opens with B, the cursor goes down and wraps upwards to the last
    row, Quit, and B closes it; the clock does not run while it is open,
    and the B that closed it does not open it again. The three campers'
    rows, with their levels, HP and experience, and the 500 G."""
    sess = the_party(core)
    open_the_pause_menu(sess)
    before = sess.word("ticks")
    golden("menu-cursor-0", sess.image(), core)
    press(sess, "down")
    press(sess, "down")
    assert row(sess) == 2
    golden("menu-cursor-2", sess.image(), core)
    for _ in range(3):
        press(sess, "up")
    assert row(sess) == menu_row(sess, "MENU_END"), "up from the first did not wrap"
    golden("menu-cursor-quit", sess.image(), core)
    assert sess.word("ticks") == before, "the clock ran with the menu open"
    press(sess, "b", 10)
    assert not sess.byte("menu_open")
    sess.run(30)
    assert not sess.byte("menu_open"), "the B that closed the menu opened it again"
    golden("menu-closed", sess.image(), core)


def test_a_map_with_bg3_comes_back_from_the_menu_as_it_was(core):
    """The menu is in mode 2, where BG3 holds the offsets that raise its
    text's columns and an HDMA writes BG3's scroll —see the runtime's
    `menu_lines.s`—. The depot's panorama is in BG3, in mode 1, and scrolls
    on its own: after the menu the map is, on the same tick, what it is
    without having opened it."""
    def at_the_depot(menu):
        sess = guided(core, "Depot", DEPOT, seen=True)
        sess.until("control", sess.has_control, 600, seen=True)
        arrived = sess.word("ticks")
        if menu:
            open_the_pause_menu(sess)
            press(sess, "b", 10)
            assert not sess.byte("menu_open")
        while sess.word("ticks") - arrived < 60:
            sess.console.run(1)
        return fifteen_bits(sess.image())
    assert at_the_depot(menu=True) == at_the_depot(menu=False)


def test_b_while_walking_opens_the_menu_at_the_end_of_the_step(core):
    """RM2k notes the request and serves it when the hero is still:
    halfway through a step the menu does not open, and it opens as soon as
    the step ends, with the hero standing on their cell."""
    sess = the_party(core)
    sess.console.hold("left")
    for _ in range(3):
        sess.console.run(1)
    assert sess.byte("step_left"), "the hero did not start walking"
    sess.console.hold("left", "b")
    sess.console.run(1)
    sess.console.hold()
    assert not sess.byte("menu_open"), "the menu opened halfway through the step"
    assert access(sess) & REQUESTED, "the B halfway through the step was not noted"
    for _ in range(20):
        if sess.byte("menu_open"):
            break
        sess.console.run(1)
    assert sess.byte("menu_open"), "the menu did not open when the step ended"
    assert sess.byte("step_left") == 0
    assert sess.word("hero_x") % 16 == 0, "the hero was left between two cells"


def test_the_menu_shows_the_hp_an_event_left(core):
    """What taro reported while playing A Blurred Line: the menu's number
    never moved, because the HP were baked into the row's block. The three
    digits are written by the ROM from `FAR_HP`."""
    sess = the_party(core)
    the_fire_eater(sess, SMALL_TRICK)
    for actor, left in SINGED.items():
        assert hp(sess, actor) == left, (
            "actor %d has %d HP and not %d" % (actor, hp(sess, actor), left))
    open_the_pause_menu(sess)
    golden("menu-hp", sess.image(), core)


def test_the_menus_hp_really_changes():
    """And the control that the case above measures something: its golden
    is not the one with the whole party. Without this a golden frozen from
    a ROM that baked the maximum would defend the bug."""
    distinct = sum(1 for a, b in zip(frozen("menu-cursor-0"), frozen("menu-hp"))
                   if a != b)
    assert distinct > 50, (
        "the menu's golden with the singed party is the one with the whole "
        "party: %d pixels of difference" % distinct)


# --- saving from the menu ----------------------------------------------------


def test_save_from_the_menu(saving, core):
    """Save opens the slot screen; choosing the first slot saves and goes
    back to the menu with the cursor on Save, like `Scene_Save`; and B on
    the slot screen opened again goes back to the menu too.

    What A Blurred Line's case added —the slot screen composing its
    leaders' names over the menu's text, the bank's `Order::Apart`— stays
    there: the test game's bank fits in the order it is drawn."""
    sess = saving
    open_the_pause_menu(sess)
    save = menu_row(sess, "MENU_SAVE")
    cursor_to(sess, save, "pause menu")
    press(sess, "a", TITLE_HEADROOM)          # the slot screen
    press(sess, "a", TITLE_HEADROOM)          # the first slot
    assert has_saved_game(sess), "the game was not saved"
    assert sess.byte("menu_open"), "after saving the menu closed"
    assert row(sess) == save
    golden("menu-saved", sess.image(), core)
    press(sess, "a", TITLE_HEADROOM)          # the slots again, with a name
    press(sess, "b", TITLE_HEADROOM)          # and back without saving
    assert sess.byte("menu_open"), "B on the slot screen closed the menu"
    golden("menu-saved", sess.image(), core)


# --- the night watch: the permissions ----------------------------------------


def test_save_forbidden_is_grey_and_does_nothing(core):
    """Saving off-limits: Save is grey and A does not open the slot
    screen."""
    sess = the_party(core)
    ask_the_night_watch(sess, SAVING)
    assert access(sess) & NO_SAVE, "the night watch did not forbid saving"
    open_the_pause_menu(sess)
    cursor_to(sess, menu_row(sess, "MENU_SAVE"), "pause menu")
    press(sess, "a", TITLE_HEADROOM)
    golden("menu-without-save", sess.image(), core)
    assert sess.byte("menu_open") and row(sess) == menu_row(sess, "MENU_SAVE")


def test_menu_forbidden_b_does_not_open_it(core):
    sess = the_party(core)
    ask_the_night_watch(sess, THE_MENU)
    assert access(sess) & NO_MENU
    tap(sess, "b")
    sess.console.run(40)
    assert not sess.byte("menu_open"), "the menu opened while forbidden"
    assert not access(sess) & REQUESTED, "a menu request was left noted"
    ask_the_night_watch(sess, NOTHING)
    assert not access(sess) & (NO_SAVE | NO_MENU | NO_ESCAPE)
    open_the_pause_menu(sess)


def test_escape_forbidden_is_its_bit_and_nothing_else(core):
    """`ChangeEscapeAccess` at 0 sets bit 2 and only that one. Until
    2026-09-12 the opcode's operand was the permission's number and the ROM
    derived the bit with an `inc a`: 2 gave $03, forbidding saving and the
    menu at once and not touching escaping."""
    sess = the_party(core)
    ask_the_night_watch(sess, RUNNING_AWAY)
    assert access(sess) & NO_ESCAPE, "the night watch did not forbid escaping"
    assert not access(sess) & NO_SAVE, "it took the save permission down with it"
    assert not access(sess) & NO_MENU, "it took the menu permission down with it"


def test_the_permissions_travel_in_the_save(saving):
    """Saving and running away off-limits, saved at the save point —which
    `OpenSaveMenu` opens whatever the menu allows—, and loaded from the
    title: both come back from the SRAM."""
    sess = saving
    ask_the_night_watch(sess, SAVING)
    ask_the_night_watch(sess, RUNNING_AWAY)
    assert access(sess) & (NO_SAVE | NO_ESCAPE) == NO_SAVE | NO_ESCAPE
    back_to_the_landing(sess)
    save_at_the_camp(sess, 0)
    load(sess, 0)
    assert access(sess) & NO_SAVE, "the save permission did not come back from SRAM"
    assert access(sess) & NO_ESCAPE, "the escape permission did not come back from SRAM"


# --- End Game ----------------------------------------------------------------

YES, NO = 0, 1


def enter_end_game(sess):
    open_the_pause_menu(sess)
    cursor_to(sess, menu_row(sess, "MENU_END"), "pause menu")
    press(sess, "a", TITLE_HEADROOM)
    assert sess.byte("menu_open")


def test_end_game_looks_like_its_goldens(core):
    """It enters with the cursor on "Yes", like the RPG_RT, down moves it
    to "No", and down again wraps around."""
    sess = the_party(core)
    enter_end_game(sess)
    golden("end", sess.image(), core)
    press(sess, "down")
    golden("end-no", sess.image(), core)
    press(sess, "down")
    golden("end", sess.image(), core)


@pytest.mark.parametrize("button", ("no", "b"))
def test_no_and_b_go_back_to_the_menu(core, button):
    """"No", and B on "Yes", go back to the menu with the cursor on Quit,
    without the clock running; the menu closes afterwards as always."""
    sess = the_party(core)
    enter_end_game(sess)
    before = sess.word("ticks")
    if button == "no":
        press(sess, "down")
        press(sess, "a", TITLE_HEADROOM)
    else:
        press(sess, "b", TITLE_HEADROOM)
    assert sess.byte("menu_open"), "End Game closed the menu"
    golden("menu-cursor-quit", sess.image(), core)
    assert sess.word("ticks") == before, "the clock ran in End Game"
    press(sess, "b", 10)
    assert not sess.byte("menu_open")


def test_yes_goes_back_to_the_title(core):
    """"Yes" on the bandstand, whose song plays: the song starts fading
    out, the ROM resets, the title is the one of power-on, and "New Game"
    starts the game again on the meadow."""
    sess = boot(core)
    go_to(sess, "Bandstand")
    sess.until_control()
    assert not sess.byte("music_off"), "the bandstand plays nothing: no fade to see"
    enter_end_game(sess)
    tap(sess, "a")
    assert sess.byte("bgm_fade"), "\"Yes\" did not fade the song out"
    assert frames_until_reset(sess, 600) is not None, "\"Yes\" did not reset the ROM"
    # The boot, and the title up, as at power-on.
    sess.console.run(sess.symbol("BOOT_FRAMES") + TITLE_HEADROOM)
    golden("game-over-title", sess.image(), core)
    pass_title(sess)
    assert frames_until_back(sess) is not None, "after End Game the game did not start again"
    sess.until("control on the meadow", sess.has_control, 600)
    assert sess.map_() == MEADOW and sess.cell() == START
