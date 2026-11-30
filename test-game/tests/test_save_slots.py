"""A save slot whose checksum does not add up: a slot cut in the middle of
`save_game` —the power gone while the copy lasts— keeps the old header
over data that is half new. Since 2026-11-29 the checksum is a CRC-16 and
the slot screen computes it for every slot it opens with: a torn slot says
"- Damaged -" where the leader's name goes, and choosing it on the title's
slot screen does nothing. Saving
over it mends it.

The tear is the saved game's second half overwritten with its own bytes
inverted, the header left as it was. Until 2026-11-29 this game had no
title, the boot loaded slot 0 and a torn one started a new game; the title
half was A Blurred Line's `test_a_torn_save_shows_damaged_and_does_not_load`.

Seen red with the runtime before the change: the slot screen showed slot 0
with its party and "Lv", and the golden is not that.
"""

import pytest

from rm2k_snes_harness import core_name, golden

from play import (CAMP, CONTINUE, boot, TITLE_HEADROOM, cursor_to, load, pass_title, playing,
                  run_case, save_at_the_camp, tap, to_the_camp)


# The slots' mark: `sram_signature` in `advocate.toml`.
MAGIC = b"TEST"
# A switch of the camp's, set before saving the game made another build's.
SWITCH = 1759


def tear(sess, slot=0):
    """The second half of the slot's saved game, inverted."""
    data = (slot * sess.symbol("SRAM_STRIDE")
            + sess.symbol("SRAM_DATA") - sess.symbol("SRAM_WINDOW"))
    n = sess.symbol("SAVE_BYTES")
    half = n // 2
    rest = sess.console.sram(data + half, n - half)
    sess.console.write_sram(data + half, bytes(b ^ 0xFF for b in rest))


def test_a_torn_slot_shows_damaged_and_saving_mends_it(core):
    if core_name(core) == "bsnes":
        # As in `test_save.py`: bsnes keeps the SRAM between tests and does
        # not let it be cleared, and the save is the ROM's.
        pytest.skip("bsnes keeps the SRAM between tests and does not let it be cleared")
    sess = playing(core, "variables-saved")
    try:
        sess.screen_up()
        sess.choose()
        assert sess.variable(17) == 12
        tear(sess)
        # "New Game" starts from nothing. The title lights "Continue" for
        # the torn slot: it looks at the header, which is whole, and the
        # slot screen is where it says it is damaged.
        sess.reset()
        pass_title(sess)
        sess.until("control", sess.has_control, 600)
        assert sess.variable(17) == 0, "the torn slot loaded"
        run_case(sess, "variables-saved")
        sess.screen_up()
        golden("slot-damaged", sess.image(), core)
        # Saving over it is allowed, and what it saves loads.
        sess.choose()
        load(sess)
        assert sess.variable(17) == 12, "the slot saved over the torn one did not load"
    finally:
        sess.console.write_sram(0, bytes(len(sess.console.sram())))


def test_the_torn_slot_does_not_load_from_the_title(core):
    """Next to a good slot, the torn one shows "- Damaged -" on the title's
    slot screen too, and choosing it leaves the player there: it neither
    loads nor starts a new game. The good one still loads. A Blurred Line's
    `test_a_torn_save_shows_damaged_and_does_not_load`, until 2026-11-29."""
    if core_name(core) == "bsnes":
        pytest.skip("bsnes keeps the SRAM between tests and does not let it be cleared")
    sess = boot(core)
    try:
        to_the_camp(sess)
        save_at_the_camp(sess, 0)
        save_at_the_camp(sess, 1)
        tear(sess, 1)
        sess.reset()
        sess.console.run(TITLE_HEADROOM)
        cursor_to(sess, CONTINUE, "title")
        tap(sess, "a")
        sess.screen_up()
        cursor_to(sess, 1, "slot screen")
        sess.console.run(10)
        golden("slots-torn", sess.image(), core)
        tap(sess, "a")
        sess.console.run(TITLE_HEADROOM)
        assert sess.byte("menu_open"), "choosing the torn slot closed the screen"
        assert sess.word("ticks") == 0, "choosing the torn slot started the game"
        cursor_to(sess, 0, "slot screen")
        tap(sess, "a")
        sess.until("control", sess.has_control, 600)
        assert sess.map_() == CAMP, "the good slot next to the torn one did not load"
    finally:
        sess.console.write_sram(0, bytes(len(sess.console.sram())))


def _sum(bytes_):
    return sum(bytes_) & 0xFFFF


def from_another_build(sess, saved, kind):
    """The whole slot —from `SRAM_MAGIC`— of a game saved by another build,
    made of the bytes of `saved`, which are those of one of this one: one
    variable less from the middle of the save, which is what happened when
    A Blurred Line's `release` and `test-main` were joined, and zeros
    behind, with which an additive checksum adds up just the same."""
    half = len(saved) // 2
    sequence = saved[:half] + saved[half + 2:] + bytes(2)
    magic = MAGIC
    if kind == "without-header":
        # A build from before the save carried its format: the checksum and
        # the data stuck together, with nothing in between.
        return magic + _sum(sequence).to_bytes(2, "little") + sequence
    length = sess.symbol("SAVE_BYTES")
    signature = sess.symbol("GAME_SIGNATURE")
    if kind == "other-length":
        length -= 2
    else:
        signature ^= 0x0100
    padding = bytes(sess.symbol("SRAM_DATA") - sess.symbol("SRAM_MAGIC") - 10)
    return (magic + _sum(sequence).to_bytes(2, "little")
            + length.to_bytes(2, "little") + signature.to_bytes(2, "little")
            + padding + sequence)


def replace_slot(sess, slot, kind):
    """Slot `slot`'s game, which has to be one of this build's, turned into
    another build's."""
    window = sess.symbol("SRAM_WINDOW")
    base = slot * sess.symbol("SRAM_STRIDE")
    saved = sess.console.sram(base + sess.symbol("SRAM_DATA") - window,
                              sess.symbol("SAVE_BYTES"))
    other = from_another_build(sess, saved, kind)
    sess.console.write_sram(base + sess.symbol("SRAM_MAGIC") - window,
                            other + bytes(sess.symbol("SRAM_STRIDE") - len(other)))


@pytest.mark.parametrize("kind", ["without-header", "other-length", "other-signature"])
def test_a_save_from_another_build_looks_empty_and_does_not_load(core, kind):
    """A game of another format is "there is no game": the slot screen shows
    it empty —the same golden for the three kinds—, and choosing it neither
    loads nor starts the game. Empty and not damaged: it is not a save of
    this game cut halfway but one this build cannot read, as RPG_RT does not
    list a save of another game. `without-header` is the one that really
    existed, from builds before the save carried its format. A Blurred
    Line's, until 2026-11-29."""
    if core_name(core) == "bsnes":
        pytest.skip("bsnes keeps the SRAM between tests and does not let it be cleared")
    sess = boot(core)
    try:
        to_the_camp(sess)
        save_at_the_camp(sess, 0)
        sess.turn_on(SWITCH)
        save_at_the_camp(sess, 1)
        replace_slot(sess, 1, kind)
        sess.reset()
        sess.console.run(TITLE_HEADROOM)
        cursor_to(sess, CONTINUE, "title")
        tap(sess, "a")
        sess.screen_up()
        golden("slots-other-build", sess.image(), core)
        cursor_to(sess, 1, "slot screen")
        tap(sess, "a")
        sess.console.run(TITLE_HEADROOM)
        assert sess.byte("menu_open"), "choosing the other build's game closed the screen"
        assert sess.word("ticks") == 0, "choosing it started the game"
        assert not sess.switch(SWITCH), "the other build's game loaded"
    finally:
        sess.console.write_sram(0, bytes(len(sess.console.sram())))


def test_a_save_from_another_build_is_no_save(core):
    """Nor does it count as a save on the title: "Continue" greyed."""
    if core_name(core) == "bsnes":
        pytest.skip("bsnes keeps the SRAM between tests and does not let it be cleared")
    sess = boot(core)
    try:
        to_the_camp(sess)
        save_at_the_camp(sess, 1)
        replace_slot(sess, 1, "other-signature")
        sess.reset()
        sess.console.run(TITLE_HEADROOM)
        assert not sess.byte("title_saved"), "the title counted it as a save"
    finally:
        sess.console.write_sram(0, bytes(len(sess.console.sram())))
