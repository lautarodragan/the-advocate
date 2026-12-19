"""A medicine for the whole party —`entire_party`— used from the battle's
Item command: the canteen, map 521, where the arena's team starts a battle
hurt and with three of them.

RM2k's rule is easyrpg's. `Scene_Battle::ItemSelected` asks for nobody: it
makes the action with the party as its target and goes on to the next actor.
The item is spent once. When the turn comes, `Game_BattleAlgorithm::Item`
runs on each member, in the party's order, **the fallen too**, and each one's
results are shown under the item's line before the next one's: the HP, the SP,
the conditions it removed. One it does nothing to —its `actor_set` leaves it
out, or it only raises the fallen and that one stands— shows no line, and the
next one's comes right after. A fallen one gets no HP from an item that does
not raise it, but does get its SP: `ApplyHpEffect` looks at whether it is dead
and `ApplySpEffect` does not.

Each case is the same battle: Kael sixty HP and five SP short, Mira fallen and
twenty SP short, and Tobb thirty HP and twenty SP short, under Barbs.

In snes9x and in bsnes. Seen red with the tools before the change: A on the
item asked on whom, and only that one got it. Tobb's lines show another thing
it had: after an item's SP line, the conditions it removed said the SP again.
"""

import pytest

from battle import Fight, item, until_the_battle
from play import boot, go_to
from test_battle_special_items import open_the_items
import rules

KAEL, MIRA, TOBB = 7, 8, 9
FEAST, MESS_TIN, REVEILLE = 321, 322, 323
BARBS = 4


def hp_line(actor, points):
    return points_line(actor, "health_points", points)


def sp_line(actor, points):
    return points_line(actor, "spirit_points", points)


def points_line(actor, what, points):
    terms = rules.terms()
    return " ".join(("%s %s %d%s" % (
        rules.actor(actor).name, terms.get(what, ""), points,
        terms.get("hp_recovery", ""))).split())


def recovers(actor, state):
    return rules.actor(actor).name + rules.section("states")[state].get(
        "message_recovery", "")


# What each one says, in order, and what it leaves each member short of.
CASES = {
    FEAST: ([hp_line(KAEL, 40), sp_line(KAEL, 5),
             sp_line(MIRA, 10),
             hp_line(TOBB, 30), sp_line(TOBB, 10), recovers(TOBB, BARBS)],
            (20, None, 0), (0, 10, 10)),
    MESS_TIN: ([hp_line(TOBB, 30)], (60, None, 0), (5, 20, 20)),
    REVEILLE: ([recovers(MIRA, 1)], (60, "raised", 30), (5, 20, 20)),
}


@pytest.mark.parametrize("number", CASES,
                         ids=[rules.section("items")[n]["name"].lower()
                              .replace(" ", "-") for n in CASES])
def test_it_goes_on_everyone_and_asks_for_nobody(core, number):
    says, hp_short, sp_short = CASES[number]
    team = [rules.actor(a) for a in (KAEL, MIRA, TOBB)]
    sess = boot(core)
    go_to(sess, "Canteen")
    until_the_battle(sess)
    f = Fight(sess)
    f.wait("COMMAND")
    assert [f.combatant_hp(k) for k in range(3)] == [
        team[0].hp_max - 60, 0, team[2].hp_max - 30]

    open_the_items(f)
    for _ in range(f.item_place(number)):
        f.play_frames("right")
    f.play_frames()
    assert item(sess, number) == 0, "it is spent on choosing it, once"
    assert (f.mode(), f.byte("BA_ACTOR")) == ("COMMAND", 2), (
        "it asked on whom, instead of going on to Tobb")
    f.give_command(("defend",))

    used = "%s %s" % (team[0].name, rules.section("items")[number]["name"])
    said, short = [], None
    for _ in range(600):
        if f.mode() in ("COMMAND", "END"):
            break
        if f.mode() == "MESSAGE":
            sess.console.run(2)
            rows = [" ".join(r.split()) for r in f.message_rows()]
            if rows[0].startswith(used):
                said.append(" ".join(r for r in rows[1:] if r))
                short = ([m.hp_max - f.combatant_hp(k)
                          for k, m in enumerate(team)],
                         [m.sp_max - f.combatant_sp(k)
                          for k, m in enumerate(team)])
        f.play_frames()
    assert said == says
    raised = team[1].hp_max - 25 * team[1].hp_max // 100
    fallen = {None: team[1].hp_max, "raised": raised}[hp_short[1]]
    assert short == ([hp_short[0], fallen, hp_short[2]], list(sp_short))
