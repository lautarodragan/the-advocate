"""How many battles there were, and how they ended: `ControlVars` with the 4 to 7
of `ControlVariables::Other`.

RM2k counts them in the saved game, `Scene_Battle::EndBattle`: one battle more
whatever its end, and one more victory, defeat or escape. Until 2026-12-23 a
page that asked for them was left out: three of Vampires Dawn's, the game's own
menu and its ending among them.

The case `battles-counted`, from the tester's "Battle": the arena's team against
the Sentry three times, and against the Champion, whom nobody beats. It is won
once, fled from twice and lost once, so no two counts are the same but the
victories and the defeats, which `BA_RESULT` tells apart as each battle ends.
"""

from rm2k_snes_harness import engine

from battle import Fight, until_the_battle
from play import forget_saves, load, playing

AT_FIRST, BATTLES, WINS, DEFEATS, ESCAPES, SAVES = range(2680, 2686)


def flee(fight):
    fight.wait("COMMAND")
    # Poked: fleeing is a roll, and what is tested is what comes after it.
    fight.sess.console.write_ram(fight.s["BA_ESCAPE"], [100])
    for _ in range(4):
        fight.play_frames("down")
    assert fight.byte("BA_COMMAND") == fight.command("ESCAPE")
    fight.play_frames()


def lose(fight):
    for _ in range(12):
        if fight.mode() != "END":
            fight.wait("COMMAND")
        if fight.mode() == "END":
            return
        alive = [k for k in range(3) if fight.combatant_hp(k)]
        fight.play_turn([("defend",)] * len(alive))


def test_the_battles_and_their_ends_are_counted(core):
    sess = playing(core, "battles-counted")
    ends = []
    for play in (Fight.play_out, flee, flee, lose):
        until_the_battle(sess)
        fight = Fight(sess)
        play(fight)
        fight.close()
        ends.append(fight.byte("BA_RESULT"))
    escaped = sess.symbol("BA_ESCAPE_R")
    assert ends == [engine.VICTORY, escaped, escaped, engine.DEFEAT]
    sess.until("the page over", lambda: sess.switch(1401), 600)
    assert sess.variable(AT_FIRST) == 0, "a new game starts with battles"
    counted = {name: sess.variable(v) for name, v in (
        ("battles", BATTLES), ("victories", WINS),
        ("defeats", DEFEATS), ("escapes", ESCAPES))}
    assert counted == {"battles": 4, "victories": 1, "defeats": 1,
                       "escapes": 2}


def test_the_counts_come_back_with_the_saved_game(core):
    """Case `counts-saved`: the slot screen, and then the five counts read, by
    the page as it goes on after loading. The four of battles are poked, as if
    they had been fought. RM2k counts a save before writing it, so the first
    already says one, and saving again says two."""
    counts = {BATTLES: 700, WINS: 301, DEFEATS: 2, ESCAPES: 397}
    sess = playing(core, "counts-saved")
    try:
        for name, variable in (("far_battles", BATTLES), ("far_wins", WINS),
                               ("far_defeats", DEFEATS),
                               ("far_escapes", ESCAPES)):
            sess.put_word(name, counts[variable])
        sess.screen_up()
        sess.choose()                   # the first slot
        sess.until("the page over", lambda: sess.switch(1980), 600)
        assert sess.variable(SAVES) == 1
        load(sess)
        assert sess.switch(1980), "the page did not go on after loading"
        assert {v: sess.variable(v) for v in counts} == counts
        assert sess.variable(SAVES) == 1
    finally:
        forget_saves(sess)
