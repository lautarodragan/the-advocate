"""`FullHeal` after losing a battle: the party comes back with everything
full, and the next encounter is fought.

It is the bug taro found playing A Blurred Line on 2026-09-19: its
mandatory battle of map 9 is lost by design, and its defeat handler calls
`FullHeal`, which **compiled to nothing** since HP had stopped being
something only the battle lowers. So the hero stayed at zero, the first
random encounter was given up as lost without opening —"nobody standing",
`battle_run`— and the game went back to the title.

The case `lost-and-healed`, from the tester's "Battle": the arena's team,
Kael, Mira and Tobb, as the party; Wren, in no party, at 1 HP; the
Brawler's battle against the Champion, whom nobody beats, with "defeat
continues" and a defeat handler that is `FullHeal [0, 0]`; and then to the
strip, map 38, whose every step is an encounter. The team defends while the
Champion fells one a turn.

It came from A Blurred Line's suite, in the ports, on 2026-11-30, where it
was `test_heal.py`'s first half, with the party's HP poked to zero before
its page opened the battle.
"""

from rm2k_snes_harness import engine

import rules
from battle import Fight, hp, in_battle, sp, until_the_battle, walk_into_a_battle
from play import playing

KAEL, MIRA, TOBB, WREN = 7, 8, 9, 11
STRIP = 38


def lost_and_healed(core):
    sess = playing(core, "lost-and-healed")
    until_the_battle(sess)
    f = Fight(sess)
    for _ in range(12):
        if f.mode() != "END":
            f.wait("COMMAND")
        if f.mode() == "END":
            break
        alive = [k for k in range(3) if f.combatant_hp(k)]
        f.play_turn([("defend",)] * len(alive)).check()
    assert f.byte("BA_RESULT") == engine.DEFEAT, "nobody beats the Champion"
    f.close()
    sess.until("the page over", lambda: sess.switch(1401), 600)
    return sess


def test_full_heal_after_losing_fills_the_partys_hp_and_sp(core):
    sess = lost_and_healed(core)
    for actor in (KAEL, MIRA, TOBB):
        top_hp, top_sp = rules.maxima(actor)
        assert (hp(sess, actor), sp(sess, actor)) == (top_hp, top_sp), (
            "actor %d was left with %d HP and %d SP after the FullHeal, of %d "
            "and %d" % (actor, hp(sess, actor), sp(sess, actor), top_hp, top_sp))
    assert hp(sess, WREN) == 1, (
        "Wren is not in the party and the FullHeal [0, 0] filled her HP")


def test_the_encounter_after_is_fought(core):
    """The control for the whole bug: with the party healed, the strip's
    first step opens a battle instead of giving it up and going through the
    Game Over to the title."""
    sess = lost_and_healed(core)
    sess.until("control on the strip", lambda: sess.map_() == STRIP
               and sess.has_control(), 600)
    walk_into_a_battle(sess, "up", 600)
    assert in_battle(sess)
    for _ in range(120):
        sess.console.run(1)
        assert not sess.byte("GO_WAIT"), "the encounter went to the Game Over"
    assert in_battle(sess), "the battle did not stay open"
