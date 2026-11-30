"""An enemy's SP, turn by turn, and a skill cast with an SP weapon in hand.

The annex's Conjurer hands Kael the Steel Gauntlet, whose every attack
costs 3 SP, teaches him Firestorm and calls the Coven, troop 23: an Imp,
whose two actions are its attack and Hex, rated alike, and a Wasp. Hex
costs 8 of the Imp's 24 SP, so it pays for three and then
`SelectEnemyAiActionRpgRtCompat` leaves it out —the possible actions are
the ones its SP can pay for—, and the Imp only attacks: after every turn
its SP is 24 less 8 per Hex so far, never less. Each Hex lands inside
RM2k's range (`rules.skill_range`), halved on whoever defends.

And Kael's Firestorm, a skill on every enemy, asks for no target and
charges its own 20 SP, not the Gauntlet's 3 as well: the weapon's cost is
an attack's (`Algo::Normal`), and his attacks afterwards pay it, each.

They were A Blurred Line's `test_ag7_and_the_plant.py`, on its troop 113
—the Tangle Wire's ShortCircuit and AG7's BombsAway with the Grenade
Launcher— and the test page `battle-113`, until 2026-11-30. That a
weapon's SP is charged on every attack is the Armorer's too, in
`test_battle_weapon_past_255.py`.
"""

from battle import (Fight, check_attacks, check_turns, fighters_of, talk,
                    to_the_annex, until_it_happens, until_the_battle)
from play import boot
import rules

KAEL = 7
GAUNTLET = 301
FIRESTORM, HEX = 10, 68
CONJURER = 37
COVEN = 23
# The turns the team defends while the Imp spends its SP: enough for three
# Hexes at even odds, and one more action after them.
DEFENDING = 10


def at_the_conjurer(core):
    sess = boot(core)
    to_the_annex(sess)
    talk(sess, CONJURER)
    until_the_battle(sess)
    f = Fight(sess)
    f.wait("COMMAND")
    return sess, f


def fighters(sess):
    kael = rules.actor(KAEL, equipment=[GAUNTLET, 0, 0, 0, 0])
    return fighters_of(sess, [kael, rules.actor(8), rules.actor(9)],
                       rules.troop_enemies(COVEN))


def test_the_coven_is_the_expected_one():
    """What the tests below assume of the database, so that a change there
    does not leave them passing along another path."""
    imp, wasp = rules.troop_enemies(COVEN)
    assert rules.enemy_actions(imp.number) == [(5, None), (5, HEX)]
    cost = rules.section("skills")[HEX]["sp_cost"]
    assert imp.sp_max // cost == 3 and imp.sp_max % cost == 0, (
        "the case wants the Imp's SP to pay for three Hexes exactly")
    assert rules.enemy_actions(wasp.number) == [(5, None)]


def test_the_imp_pays_for_each_hex_and_stops_when_it_cannot(core):
    """The team defends; after each turn the Imp's SP is what its Hexes so
    far left, and once it cannot pay for one it does something else. Tried
    seed by seed until a battle shows the three Hexes and an action after
    them: at even odds, which seed is not the point."""
    sess, f = at_the_conjurer(core)
    g = sess.symbol("BA_PARTY_MAX")
    imp = rules.troop_enemies(COVEN)[0]
    cost = rules.section("skills")[HEX]["sp_cost"]

    def play():
        turns, books = [], []
        for _ in range(DEFENDING):
            if f.mode() != "COMMAND":
                break
            turns.append(f.play_turn([("defend",)] * 3).check())
            hexes = [a for t in turns for a in t.actions()
                     if a.who == g and a.kind == "SKILL"]
            books.append((len(hexes), f.combatant_sp(g)))
        return turns, books

    def spent_and_went_on(result):
        turns, books = result
        acted = [(n, a) for n, t in enumerate(turns) for a in t.actions()
                 if a.who == g]
        hexes = [n for n, a in acted if a.kind == "SKILL"]
        return len(hexes) == 3 and any(n > hexes[-1] for n, _ in acted)

    (turns, books), _seed = until_it_happens(sess, play, spent_and_went_on)
    for n, (hexes, sp) in enumerate(books):
        assert sp == imp.sp_max - cost * hexes, (
            "after turn %d and %d Hexes the Imp has %d SP, and RM2k leaves %d"
            % (n + 1, hexes, sp, imp.sp_max - cost * hexes))
    party = fighters(sess)
    check_attacks(turns, party)
    for a in (a for t in turns for a in t.actions()
              if a.who == g and a.kind == "SKILL"):
        assert a.skill == HEX, a
        low, high = rules.skill_range(HEX, imp, party[a.target])
        # `BA_MEFFECT` is the effect before a defender halves it.
        assert low <= -a.effect <= high, (
            "Hex did %d, and RM2k's range is %d to %d"
            % (-a.effect, low, high))
        taken = -a.effect // 2 if a.defending[a.target] else -a.effect
        assert a.lost[a.target] == min(taken, a.before[a.target]), a


def test_firestorm_with_the_gauntlet_costs_its_own_sp(core):
    """Firestorm on the Coven, Mira and Tobb defending: no target asked,
    a roll on each enemy inside the range, and Kael's SP less Firestorm's
    20 and nothing more. Then three attacks on the Imp, 3 SP each."""
    sess, f = at_the_conjurer(core)
    g = sess.symbol("BA_PARTY_MAX")
    party = fighters(sess)
    kael = party[0]
    assert kael.weapon_sp == 3
    place = sorted(set(kael.skills) | {FIRESTORM}).index(FIRESTORM)
    turn = f.play_turn([("skill", place), ("defend",), ("defend",)])
    check_turns([turn])
    hits = {a.target: a for a in turn if a.kind == "SKILL" and a.who == 0}
    assert sorted(hits) == [g, g + 1], hits
    for target, a in hits.items():
        low, high = rules.skill_range(FIRESTORM, kael, party[target])
        assert low <= -a.effect <= high, (
            "Firestorm did %d to %d, and RM2k's range is %d to %d"
            % (-a.effect, target, low, high))
    cost = rules.section("skills")[FIRESTORM]["sp_cost"]
    assert f.combatant_sp(0) == kael.sp_max - cost, (
        "Kael's SP after Firestorm with the Gauntlet: %d of %d"
        % (f.combatant_sp(0), kael.sp_max))
    turns = []
    for _ in range(3):
        if f.mode() != "COMMAND":
            break
        # The Imp is the first enemy, and the cursor's first while it stands.
        turns.append(f.play_turn([("attack", 0), ("defend",), ("defend",)]))
    check_turns(turns)
    attacks = len([a for t in turns for a in t.attacks() if a.who == 0])
    assert attacks == 3, "Kael attacked %d times" % attacks
    assert f.combatant_sp(0) == kael.sp_max - cost - kael.weapon_sp * attacks
