"""Saving the game to the cartridge's SRAM at the camp's save point, and
loading it from the title's "Continue".

The save point, map 33, is an `OpenSaveMenu` on A: the slot screen opens
inside the interpreter, a slot is chosen with the cursor, the game is saved
there and the page goes on. What is saved is said by `save_table` in
`runtime/bank1.s`.

Saving does not change a pixel, so what is looked at is what matters: that
what was saved survives turning the console off. That is why the tests
**really reset the console** instead of reading its RAM: the SRAM survives
the reset and the WRAM does not, so if the game comes back it came out of
the cartridge.

In snes9x alone: bsnes keeps the SRAM from one console to the next and does
not let it be cleared, so every test after one that saves would find its
game. The slot screen's goldens are at the end.

They came from A Blurred Line's `test_save.py`, `test_save_golden.py` and
the slot half of `test_repeat.py`, in the ports, on 2026-11-29, where they
saved from a test page on Lashe City's map.
"""

import pytest

from rm2k_snes_harness import core_name, golden

from play import (CAMP, CAMP_LANDING, MEADOW, START, boot, cursor_to,
                  forget_saves, load, pass_title, playing, save_at_the_camp,
                  screen_opened, tap, to_the_camp)

# A switch of the camp's, 1750-1759 —the ROM's switch table ends at 2047—,
# turned on from outside before saving: setup, like the lock below. What is
# tested is that the world comes back.
SWITCH = 1759

# `REPEAT_WAIT` and `REPEAT_EVERY` from `control.s`: see `test_repeat.py`.
WAIT = 23
EVERY = 4


@pytest.fixture
def camp(core):
    """A game on the camp's landing, with control, which forgets its saves
    afterwards."""
    if core_name(core) == "bsnes":
        pytest.skip("bsnes keeps the SRAM between tests and does not let it be cleared")
    sess = boot(core)
    to_the_camp(sess)
    try:
        yield sess
    finally:
        forget_saves(sess)


def magic(sess, slot):
    """The four bytes of the slot's mark, from the SRAM."""
    at = (sess.symbol("SRAM_MAGIC") - sess.symbol("SRAM_WINDOW")
          + slot * sess.symbol("SRAM_STRIDE"))
    return sess.console.sram(at, 4)


def has_saved_game(sess, slot=0):
    return magic(sess, slot) == b"TEST"


def test_the_save_point_saves_and_continue_brings_it_back(camp):
    """The slot carries the game's mark —`sram_signature`, not the
    garbage it boots with—, and after the reset "Continue" brings the game
    back where it was saved, with the world as it was."""
    camp.turn_on(SWITCH)
    save_at_the_camp(camp)
    assert has_saved_game(camp), (
        "the SRAM does not carry the mark of a saved game: %r"
        % magic(camp, 0))
    load(camp)
    assert camp.map_() == CAMP, "the game came back on map %d" % camp.map_()
    assert camp.cell() == CAMP_LANDING, "it came back at %s" % (camp.cell(),)
    assert camp.switch(SWITCH), "switch %d did not survive the reset" % SWITCH


def test_new_game_ignores_the_saved_game(camp):
    """And "New Game", with a game saved, starts on the meadow with the
    world new: the half that can break without anyone finding out."""
    camp.turn_on(SWITCH)
    save_at_the_camp(camp)
    camp.reset()
    pass_title(camp)
    camp.until("control", camp.has_control, 600)
    assert camp.map_() == MEADOW and camp.cell() == START
    assert not camp.switch(SWITCH), "New Game loaded the saved switch"


# The tester's two cases that save in the middle of their page, and the map
# each saves on: `saved-mid-page` on the meadow, where it runs, and
# `saved-after-a-teleport` on the garden, map 2, after a `Teleport` there
# —its page goes on in the meadow's bytecode, carried: see
# `code_carry_before` in the runtime—. Each sets variable 2700 to 1, opens
# the slot screen, and then sets it to 2, waits and turns switch 1980 on.
SAVED_MID_PAGE = {"saved-mid-page": MEADOW, "saved-after-a-teleport": 2}


@pytest.mark.parametrize("case", sorted(SAVED_MID_PAGE))
def test_a_page_that_saved_goes_on_after_loading(core, case):
    """RM2k's saved game carries the page that was running —its
    `SaveEventExecState`—, and loading it the page goes on with the command
    after `OpenSaveMenu`, as Vampires Dawn's intro needs. So the game loads
    with variable 2700 at the 1 it was saved with, and the page sets it to
    2 and turns 1980 on again, as it did before the reset."""
    if core_name(core) == "bsnes":
        pytest.skip("bsnes keeps the SRAM between tests and does not let it be cleared")
    sess = playing(core, case)
    try:
        sess.screen_up()
        sess.choose()                   # the first slot
        sess.until("the page over", lambda: sess.switch(1980), 600)
        assert sess.variable(2700) == 2
        load(sess)
        assert sess.map_() == SAVED_MID_PAGE[case], (
            "the game came back on map %d" % sess.map_())
        assert sess.switch(1980) and sess.variable(2700) == 2, (
            "the page that saved did not go on after loading: variable 2700 "
            "is %d and switch 1980 %s"
            % (sess.variable(2700), "on" if sess.switch(1980) else "off"))
    finally:
        forget_saves(sess)


def test_the_locked_direction_comes_back(camp):
    """A locked hero is saved locked, like RM2k's
    `party_location.lock_facing`, and with where they tried to go, which is
    where the A looks. The lock is set from outside: setup, like the
    switch."""
    # Locked while the slot screen is up, after the A on the save point:
    # locked to the left, the A would not have found it.
    open_the_slots(camp)
    camp.put_byte("hero_lock", 1)
    camp.put_byte("hero_heading", camp.symbol("DIR_LEFT"))
    tap(camp, "a")
    camp.until_control()
    assert has_saved_game(camp)
    load(camp)
    assert camp.byte("hero_lock"), "the hero was saved locked and came back free"
    assert camp.byte("hero_heading") == camp.symbol("DIR_LEFT"), (
        "they came back locked but without where they tried to go")


def test_without_a_save_continue_is_greyed(core):
    """A console with nothing saved: the title has no game to offer —the
    SRAM it powers on with is garbage or zeros, and the mark and the CRC
    tell it apart from a game—, and New Game starts on the meadow."""
    if core_name(core) == "bsnes":
        pytest.skip("bsnes keeps the SRAM of the tests before")
    sess = boot(core)
    assert sess.map_() == MEADOW
    sess.reset()
    sess.console.run(60)
    assert not sess.byte("title_saved"), "the title counted a save"


@pytest.mark.parametrize("chosen", (0, 1))
def test_the_chosen_slot_and_no_other(camp, chosen):
    """The cursor's slot is the one written, and the other is not: if the
    offset were ignored both would write to the first and a test of one
    would half pass."""
    save_at_the_camp(camp, chosen)
    assert has_saved_game(camp, chosen), (
        "saving to slot %d was asked for and no game was left there" % chosen)
    other = 1 - chosen
    assert not has_saved_game(camp, other), (
        "saving to slot %d also wrote to %d" % (chosen, other))


def test_cancel_neither_saves_nor_changes_the_slot(camp):
    """B closes the screen without writing, and `slot` stays as it was:
    drawing the list overwrites it —`slot_full` addresses the SRAM with
    it— and without restoring it, cancelling would leave the game "loaded"
    from the last row drawn."""
    save_at_the_camp(camp, cancel=True)
    assert camp.byte("menu_open") == 0, "the screen is still open"
    assert camp.byte("slot") == 0xFF, (
        "cancelling left `slot` at %d" % camp.byte("slot"))
    for n in range(camp.symbol("SRAM_SLOTS")):
        assert not has_saved_game(camp, n), "slot %d was written anyway" % n


def test_the_four_slots_fit_in_the_sram(core):
    """The last slot ends inside the cartridge's SRAM, and a saved game in
    its stride: `SAVE_BYTES` grows with every field the save carries, and
    the day it passes `SRAM_STRIDE` each slot would step on the end of the
    previous one without anything warning."""
    sess = boot(core)
    length, stride = sess.symbol("SAVE_BYTES"), sess.symbol("SRAM_STRIDE")
    slots = sess.symbol("SRAM_SLOTS")
    assert sess.symbol("SRAM_DATA") - sess.symbol("SRAM_MAGIC") + length <= stride, (
        "a saved game takes %d bytes and the slots are every %d" % (length, stride))
    end = (sess.symbol("SRAM_MAGIC") - sess.symbol("SRAM_WINDOW")
           + slots * stride)
    assert end <= sess.symbol("SRAM_SIZE"), (
        "the %d slots end at $%04X and the SRAM is $%04X bytes"
        % (slots, end, sess.symbol("SRAM_SIZE")))


def open_the_slots(sess):
    """A on the save point, in frames, until its slot screen is up."""
    for _ in range(6):
        sess.console.hold("a")
        sess.console.run(4)
        sess.console.hold()
        if screen_opened(sess):
            break
    sess.screen_up()


def frames_it_moves_on(sess, frames, *buttons):
    """The frames, from the first with `buttons` held, on which the slot
    screen's cursor changed."""
    sess.console.hold(*buttons)
    moves, before = [], sess.byte("title_sel")
    for n in range(frames):
        sess.console.run(1)
        now = sess.byte("title_sel")
        if now != before:
            moves.append(n)
            before = now
    return moves


def test_in_the_slots_held_down_does_not_wrap(camp):
    """The slot screen is `Scene_File` and not `Window_Selectable`: only the
    tap wraps around, and the repeat stays at the end. Down held from the
    first goes to the second on the press, to the third and the fourth
    repeating, and stays; a new tap goes back to the first."""
    open_the_slots(camp)
    assert camp.byte("title_sel") == 0
    moves = frames_it_moves_on(camp, 120, "down")
    first = moves[0]
    assert moves == [first, first + WAIT, first + WAIT + EVERY], (
        "it moved on frames %s" % moves)
    assert camp.byte("title_sel") == camp.symbol("SRAM_SLOTS") - 1
    frames_it_moves_on(camp, 4)
    frames_it_moves_on(camp, 2, "down")
    assert camp.byte("title_sel") == 0, (
        "the tap did not wrap around: it stayed at %d" % camp.byte("title_sel"))


def test_the_slot_screen_looks_like_its_goldens(camp, core):
    """The slot screen opened from the save point, with four empty slots,
    and the cursor two slots down —the DMA of the other tilemap—; then the
    map back after B and after A, which have to look the same: saving does
    not change a pixel."""
    open_the_slots(camp)
    golden("save", camp.image(), core)
    cursor_to(camp, 2, "slot screen")
    camp.console.run(10)
    golden("save-2", camp.image(), core)
    tap(camp, "b")
    camp.until_control()
    camp.run(20)
    golden("save-returns", camp.image(), core)
    save_at_the_camp(camp, 1)
    camp.run(20)
    golden("save-returns", camp.image(), core)
