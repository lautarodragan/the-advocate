"""A save slot whose checksum does not add up: a slot cut in the middle of
`save_game` —the power gone while the copy lasts— keeps the old header
over data that is half new. Since 2026-11-29 the checksum is a CRC-16 and
the slot screen computes it for every slot it opens with: a torn slot says
"- Damaged -" where the leader's name goes, and a cartridge without a
title, which loads slot 0 on boot, starts a new game from it. Saving over
it mends it.

The tear is the saved game's second half overwritten with its own bytes
inverted, the header left as it was. Loading it from the title, which this
game does not have, is A Blurred Line's
`test_a_torn_save_shows_damaged_and_does_not_load`.

Seen red with the runtime before the change: the slot screen showed slot 0
with its party and "Lv", and the golden is not that.
"""

import pytest

from rm2k_snes_harness import core_name, golden

from play import playing, run_case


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
        # As in `test_variables.py`: bsnes keeps the SRAM between tests and
        # does not let it be cleared, and the save is the ROM's.
        pytest.skip("bsnes keeps the SRAM between tests and does not let it be cleared")
    sess = playing(core, "variables-saved")
    try:
        sess.screen_up()
        sess.choose()
        assert sess.variable(17) == 12
        tear(sess)
        # Without a title the boot loads slot 0, and a torn one is no game.
        sess.reset()
        sess.until("control", sess.has_control, 600)
        assert sess.variable(17) == 0, "the torn slot loaded on boot"
        run_case(sess, "variables-saved")
        sess.screen_up()
        golden("slot-damaged", sess.image(), core)
        # Saving over it is allowed, and what it saves loads.
        sess.choose()
        sess.reset()
        sess.run(10)
        assert sess.variable(17) == 12, "the slot saved over the torn one did not load"
    finally:
        sess.console.write_sram(0, bytes(len(sess.console.sram())))
