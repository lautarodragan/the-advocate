"""The title screen: its three options do what they say, its menu looks
like its goldens, and its picture, which does not fit in VRAM at 8 bits,
goes at 4 in mode 1 on its own.

The menu is RPG_RT's `Scene_Title`: a window of the System with the
database's `new_game`, `load_game` and `exit_game`, and `load_game` greyed
while there is no save —choosing it then does nothing—. `Title/Title.png`
is a dusk whose every 8x8 tile differs from the others, drawn by a script
for this, so the converter takes the title's 4bpp path —the one Desert
Nightmare, The Frozen World and Vampires Dawn take— without
`--title-4bpp`, which only `lint` carries.

What is saved, and that "Continue" brings it back, is `test_save.py`; here
is what tells the options apart and the screen. The cases that save run in
snes9x alone, as there: bsnes keeps the SRAM.

They came from A Blurred Line's `test_title_drawing.py` and
`test_title_golden.py`, in the ports, on 2026-11-29, where the 4bpp path
had a cartridge of its own, `test-title-4bpp`. What stays there: ABL's
title at 8 bits, its music in the save —this game has no music yet— and
its widest leaders.
"""

import pytest

from rm2k_snes_harness import Session, core_name, golden

from play import (CAMP, CONTINUE, MEADOW, NEW_GAME, SHUTDOWN, START,
                  TITLE_HEADROOM, cursor_to, forget_saves, join_the_campers,
                  load, pass_title, save_at_the_camp, save_through_the_menu,
                  tap, to_the_camp)

SWITCH = 1759


def on_the_title(core):
    """The console powered on and the title up, nothing chosen."""
    sess = Session(core)
    sess.console.run(TITLE_HEADROOM)
    return sess


def back_on_the_title(sess):
    """The reset, and the title up again."""
    sess.reset()
    sess.console.run(TITLE_HEADROOM)
    return sess


@pytest.fixture
def saved(core):
    """A game saved in slot 0 at the camp, with SWITCH on, and the console
    back on the title; the saves are forgotten afterwards."""
    if core_name(core) == "bsnes":
        pytest.skip("bsnes keeps the SRAM between tests and does not let it be cleared")
    sess = on_the_title(core)
    pass_title(sess)
    sess.until("control", sess.has_control, 600)
    to_the_camp(sess)
    sess.turn_on(SWITCH)
    try:
        yield sess
    finally:
        forget_saves(sess)


def test_the_picture_goes_at_four_bits(core):
    """The converter sent the title at 4 bits: its picture's 8-bit tiles do
    not fit."""
    sess = on_the_title(core)
    assert sess.symbol("TITLE_BPP") == 4, (
        "the title went at %d bits: the picture fits, and the 4bpp path is "
        "no longer this game's" % sess.symbol("TITLE_BPP"))


def test_new_game_starts_on_the_starting_map(core):
    """"New Game" enters the game through the starting map, the meadow, on
    the database's cell; and the game's clock did not run while the title
    was up —`ticks` starts at zero after choosing—, which is what makes a
    ROM with a title run the map the same as one without it."""
    sess = on_the_title(core)
    sess.console.run(120)
    pass_title(sess)
    assert sess.word("ticks") <= 3, (
        "the game clock counted %d rounds on the title" % sess.word("ticks"))
    sess.until("control", sess.has_control, 600)
    assert sess.map_() == MEADOW and sess.cell() == START


def test_continue_without_a_save_does_nothing(core):
    """A on the greyed "Continue" neither opens the slot screen nor starts
    the game: RPG_RT plays its buzzer and stays."""
    if core_name(core) == "bsnes":
        pytest.skip("bsnes keeps the SRAM of the tests before")
    sess = on_the_title(core)
    assert not sess.byte("title_saved")
    cursor_to(sess, CONTINUE, "title")
    tap(sess, "a")
    sess.console.run(TITLE_HEADROOM)
    assert not sess.byte("menu_open"), "the slot screen opened without a save"
    assert sess.word("ticks") == 0, "the game started"
    golden("title-continue-greyed", sess.image(), core)


@pytest.mark.parametrize("slot", range(4))
def test_each_slot_loads_what_was_saved_in_it(saved, slot):
    """All four, one by one: saved in from the camp and loaded from the
    title. Until 2026-09-21 A Blurred Line's tests only saved in 0 and 1,
    and the fourth never loaded —taro found it playing—."""
    save_at_the_camp(saved, slot)
    load(saved, slot)
    assert saved.map_() == CAMP, "slot %d loaded map %d" % (slot, saved.map_())
    assert saved.switch(SWITCH)


def test_the_slot_screen_loads_the_chosen_one(saved):
    """Slot 1 saved after the switch, slot 0 before it: choosing slot 0
    loads slot 0. If the number the cursor chooses did not reach
    `load_game`, the first would always load and four slots would be
    one."""
    # Slot 1 with the switch on, slot 0 with it off.
    save_at_the_camp(saved, 1)
    base = saved.symbol("switches") & 0x1FFFF
    octet = saved.console.ram(base + SWITCH // 8, 1)[0]
    saved.console.write_ram(base + SWITCH // 8, [octet & ~(1 << (SWITCH % 8)) & 0xFF])
    save_at_the_camp(saved, 0)
    load(saved, 1)
    assert saved.switch(SWITCH), "slot 1 did not bring its switch"
    load(saved, 0)
    assert not saved.switch(SWITCH), "slot 0 loaded slot 1's switch"


def test_the_menu_looks_like_its_goldens(core):
    """The window, the bar on each of the three options and "Continue"
    greyed, against their goldens; down from the last wraps to the first.
    Holding down moves one line and not one a frame: the menu looks at
    edges."""
    if core_name(core) == "bsnes":
        pytest.skip("bsnes keeps the SRAM of the tests before")
    sess = on_the_title(core)
    golden("title", sess.image(), core)
    sess.console.hold("down")
    sess.console.run(20)
    sess.console.hold()
    sess.console.run(2)
    assert sess.byte("title_sel") == CONTINUE, "held down moved more than once"
    golden("title-2", sess.image(), core)
    tap(sess, "down")
    golden("title-end", sess.image(), core)
    tap(sess, "down")
    assert sess.byte("title_sel") == NEW_GAME, "down from the last did not wrap"


def test_with_a_save_continue_is_lit_and_opens_the_slots(saved, core):
    """With a save "Continue" goes in the text's colour and the bar still
    opens on "New Game", as RPG_RT; A on it opens the slot screen, and B
    comes back to the title with the bar on "Continue", where it was. And
    on the way back the picture is uploaded again and mode 1 set back: the
    slot screen draws in mode 3, and without that the 4-bit picture would
    be read as 8-bit."""
    save_at_the_camp(saved)
    back_on_the_title(saved)
    assert saved.byte("title_saved")
    golden("title-saved", saved.image(), core)
    cursor_to(saved, CONTINUE, "title")
    tap(saved, "a")
    saved.screen_up()
    golden("title-slots", saved.image(), core)
    tap(saved, "b")
    saved.console.run(60)
    assert not saved.byte("menu_open"), "B did not close the slot screen"
    assert saved.byte("title_sel") == CONTINUE
    golden("title-slots-return", saved.image(), core)


def test_the_map_after_the_title_is_in_mode_3(core):
    """After "New Game" the map is drawn in mode 3, as without a title:
    `title_load_map` calls `ppu_init`, which restores it. It is the frame no
    golden of the title looks at, and the mode before was 1."""
    sess = on_the_title(core)
    pass_title(sess)
    sess.until("control", sess.has_control, 600)
    sess.run(30)
    golden("title-then-meadow", sess.image(), core)


def test_shutdown_fades_out_and_stops(core):
    """"Shutdown" fades the screen out and stops: on a console nothing
    closes, so the screen stays black and no button does anything until
    the reset. The game does not start."""
    sess = on_the_title(core)
    cursor_to(sess, SHUTDOWN, "title")
    tap(sess, "a")
    sess.console.run(60)
    black = ((0, 0), (0, 0), (0, 0))
    assert sess.image().convert("RGB").getextrema() == black, (
        "the screen is not black after Shutdown")
    for _ in range(5):
        sess.console.hold("a")
        sess.console.run(4)
        sess.console.hold("start")
        sess.console.run(4)
    sess.console.hold()
    sess.console.run(30)
    assert sess.word("ticks") == 0, "Shutdown started the game"
    assert sess.image().convert("RGB").getextrema() == black, (
        "after Shutdown a button brought something back")


def test_the_slot_screen_shows_the_saved_party(saved, core):
    """A slot with a game shows the leader's name and level and the
    party's faces, like `Window_SaveFile` in RM2k: the Hero, who has no
    face, and Wren and Bartholomew, who joined at the camp. Saved with the
    pause menu, in the second slot."""
    join_the_campers(saved)
    assert saved.party() == [1, 11, 12]
    save_through_the_menu(saved, 1)
    back_on_the_title(saved)
    cursor_to(saved, CONTINUE, "title")
    tap(saved, "a")
    saved.screen_up()
    golden("title-slots-party", saved.image(), core)
