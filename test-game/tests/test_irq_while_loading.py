"""Loading a save from the title with an `irq_music` at every point where
one can land: no IRQ may run the title's stream with the save's song, level
or `music_off`.

Until 2026-12-17 "Continue" gave `music_off` back as the save had it some
calls before the save's song had its stream: an IRQ in between went on
reading the title's, which had ended, past its end, and did not come back.
Whether one landed there was timing: every time on bsnes loading the
bandstand, never on snes9x. Here it is forced at each call of the title's
way into the game —`forced_irq.py`—, so both cores ask the same.

**With the MSU-1 too**, where the title's stream may never have started:
its song plays from a track, and what `music` points at is the garbage the
RAM came with. What says which stream may run is not the pointer but
`music_off`, which only `music_start_done` puts at zero —the guard of that
is `tests/test_music_off.py`, at the root—.
"""

import pytest

from rm2k_snes_harness import Session

import audio
from forced_irq import Forced, forced_copy
from msu_card import card, far
from play import CONTINUE, MEADOW, forget_saves, go_to, pass_title
from test_bandstand import AT_80, BANDSTAND, OWN

FIRST, LAST = "title_loop::the_chosen", "title_loop::ready_music"
# The calls of that stretch that had the gap, and the one where the map's
# load leaves it.
IN_THE_GAP = ("enter_map", "clear_oam", "music_boot")


def save_at_the_ledger(sess):
    """On the bandstand, the ledger's `OpenSaveMenu`, slot 0: a screen with
    no ticks inside, so A is pressed in frames."""
    go_to(sess, "Bandstand")
    sess.until_control()
    sess.walk_until_blocked("down")
    for _ in range(6):
        sess.choose("a")
        if sess.byte("menu_open"):
            break
    sess.screen_up()
    sess.choose()


@pytest.mark.parametrize("msu", (False, True), ids=("spc700", "msu1"))
def test_an_irq_at_any_call_of_the_load(tmp_path, core, msu):
    if msu:
        forced = Forced(card(tmp_path / "card"), FIRST, LAST)
    else:
        forced = forced_copy(tmp_path / "copy", FIRST, LAST)
    sess = Session(core, rom=forced.rom, msu=msu)
    assert bool(far(sess, "MSU_HAS")[0]) == msu
    forced.arm(sess)
    pass_title(sess)
    sess.until("control on the meadow",
               lambda: sess.map_() == MEADOW and sess.has_control(), 600)
    try:
        save_at_the_ledger(sess)
        sess.reset()
        forced.arm(sess)
        # Hung, the game's clock never runs and this raises: what the IRQs
        # found says why, so it is asked first.
        started = True
        try:
            pass_title(sess, CONTINUE, 0)
        except AssertionError:
            started = False
        seen = forced.seen(sess)
        at = {name: (times, off) for name, times, off in seen}
        for name in IN_THE_GAP:
            assert at[name][0] == 1, (
                "no IRQ was forced at the call to %s, so this says nothing "
                "of it: %r" % (name, seen))
            assert at[name][1] == 1, (
                "the IRQ at the call to %s found `music_off` at 0, with the "
                "save's song not started; the load %s: %r"
                % (name, "went on" if started else "hung", seen))
        assert started, "the load hung: %r" % seen
        sess.until("control after loading", sess.has_control, 600)
        assert sess.map_() == BANDSTAND
        assert sess.word("song_current") == audio.song_index(sess, OWN)
        assert audio.level(sess) == (AT_80, AT_80, 256)
        if msu:
            assert far(sess, "MSU_PLAYING")[0], "the save's track does not play"
        else:
            assert audio.playing(sess) == audio.song_index(sess, OWN)
    finally:
        forget_saves(sess)
