"""The attributes in battle: a weakness or a resistance multiplies the hit,
and a skill can shift a rank for the rest of the battle.

easyrpg's `ApplyAttributeMultiplier`, RM2k 2000's path: of the attributes a
hit carries —an actor's weapon's on a normal attack, the skill's own on a
skill— the target's rank in each gives a rate, the database's `a_rate` to
`e_rate`, and the best of each kind multiplies the damage before the
critical and the variance. See `attributes.rs` in `rm2k-snes-battle` and
`battle_attributes.s` in the runtime; until 2026-10-15 neither side read
them, and every hit did the neutral damage.

The arena's Smith gives Kael the Ray Blaster (Ray) and Tobb the Cleaver
(Cut), teaches Mira Fire Bolt (Flame), and calls the Golem: weak to Ray (B,
200 %), resisting Cut and Flame (D, 50 %). **What is checked is RM2k's
arithmetic**: every hit the ROM records —`battle.Turn`— keeps the books and
lands inside easyrpg's range done from the database, times the rate. The
ranges with the rate do not overlap the neutral ones, so a hit tells
whether the rate was applied.

A skill with `affect_attr_defence` shifts, for each attribute it carries,
its target's rank one step —more resistant on an ally, weaker on an
enemy, never more than one step either way— for the rest of the battle:
easyrpg's `Game_Battler::ShiftAttributeRate`. The Warden leaves Kael alone,
teaches him Heat Barrier (the party, Flame), and calls the Drake, which
attacks or throws Flame Field at the party. Each Flame Field is told by its
size: at Kael's own rank, C, or a step more resistant, D; never the shifted
one before the barrier, never the unshifted one after it.

They were A Blurred Line's `test_battle_attributes.py` and
`test_battle_attribute_shift.py`, on its troops 114 and 69 and test pages,
until 2026-11-30.
"""

from battle import Fight, Symbols, check_attacks, fight, fighters_of
from play import boot
import rules

KAEL, MIRA, TOBB = 7, 8, 9
SMITH, WARDEN = 3, 5
GOLEM_TROOP, DRAKE_TROOP = 7, 8
RAY_BLASTER, CLEAVER = 13, 14
CUT, FLAME, RAY = 1, 2, 3
HEAT_BARRIER, FLAME_FIELD, FIRE_BOLT = 21, 22, 25


def golem():
    return rules.section("troops")[GOLEM_TROOP]["members"][0]["enemy_id"]


def rate(attribute, enemy):
    return rules.attribute_rate(
        attribute, rules.section("enemies")[enemy]["attribute_ranks"])


def team():
    return [rules.actor(KAEL, equipment=[RAY_BLASTER, 0, 0, 0, 0]),
            rules.actor(MIRA),
            rules.actor(TOBB, equipment=[CLEAVER, 0, 0, 0, 0])]


def test_the_database_is_what_it_says():
    """What the rest assumes: the Golem's ranks, the weapons' attributes,
    Fire Bolt's, and that each rate parts the ranges."""
    enemy = golem()
    assert (rate(RAY, enemy), rate(CUT, enemy), rate(FLAME, enemy)) == (
        200, 50, 50)
    items = rules.section("items")
    assert items[RAY_BLASTER]["attribute_set"][RAY - 1]
    assert items[CLEAVER]["attribute_set"][CUT - 1]
    assert rules.skill_attributes(FIRE_BOLT) == [FLAME]
    kael, mira, tobb = team()
    target = rules.enemy(enemy)
    for who, r in ((kael, 200), (tobb, 50)):
        with_rate = rules.attack_range(who, target, r)
        neutral = rules.attack_range(who, target)
        assert with_rate[1] < neutral[0] or neutral[1] < with_rate[0], who
    bolt = rules.skill_range(FIRE_BOLT, mira, target, 50)
    assert bolt[1] < rules.skill_range(FIRE_BOLT, mira, target)[0]


def fight_the_golem(core, commands):
    """The Smith's battle, with `commands(turns, alive)` each turn, until it
    ends or ten turns go by: its turns, each with its books checked."""
    sess = boot(core)
    fight(sess, SMITH)
    f = Fight(sess)
    f.wait("COMMAND")
    turns = []
    for _ in range(10):
        if f.mode() == "END":
            break
        alive = [k for k in range(3) if f.combatant_hp(k)]
        turns.append(f.play_turn(commands(turns, alive)).check())
    return sess, turns


def test_the_weapons_attributes_multiply_the_attack(core):
    """Kael and Tobb attack, Mira defends: Ray doubles Kael's hit and Cut
    halves Tobb's, each inside easyrpg's range with the rate."""
    sess, turns = fight_the_golem(
        core, lambda turns, alive: [("defend",) if k == 1 else ("attack", 0)
                                    for k in alive])
    party = Symbols(sess)["BA_PARTY_MAX"]
    weapon = {0: RAY, 2: CUT}

    def rate_of(who, target):
        if who in weapon and target >= party:
            return rate(weapon[who], golem())
        return 100
    hits = check_attacks(turns, fighters_of(
        sess, team(), rules.troop_enemies(GOLEM_TROOP)), rate_of)
    seen = {weapon[a.who] for a, _ in hits
            if a.who in weapon and a.target >= party}
    assert seen == {RAY, CUT}, "the case wants a hit from each weapon"


def test_a_skills_attribute_multiplies_its_effect(core):
    """Mira's Fire Bolt on a Golem that resists Flame: half the effect. The
    other two defend, so only the skill hits."""
    place = sorted(set(rules.actor(MIRA).skills) | {FIRE_BOLT}).index(
        FIRE_BOLT)
    sess, turns = fight_the_golem(
        core, lambda turns, alive: [("skill", place, 0) if k == 1
                                    else ("defend",) for k in alive])
    low, high = rules.skill_range(FIRE_BOLT, rules.actor(MIRA),
                                  rules.enemy(golem()), rate(FLAME, golem()))
    bolts = [a for t in turns for a in t.actions()
             if a.kind == "SKILL" and a.who == 1]
    assert bolts, "Mira never cast Fire Bolt"
    for a in bolts:
        assert a.skill == FIRE_BOLT
        assert low <= -a.effect <= high, (
            "Fire Bolt did %d, and the attribute leaves %d to %d"
            % (-a.effect, low, high))
        assert a.lost[a.target] == min(-a.effect, a.before[a.target])


# --- the shift -----------------------------------------------------------------

def flame_rate(rank):
    a = rules.section("attributes")[FLAME]
    return a["abcde"[max(0, min(4, rank))] + "_rate"]


def kaels_flame_rank():
    ranks = rules.section("actors")[KAEL].get("attribute_ranks") or []
    return ranks[FLAME - 1] if FLAME - 1 < len(ranks) else 2


def drake():
    e = rules.section("troops")[DRAKE_TROOP]["members"][0]["enemy_id"]
    return rules.section("enemies")[e]


def test_the_shift_is_what_it_says():
    barrier = rules.section("skills")[HEAT_BARRIER]
    assert barrier["affect_attr_defence"] and barrier["hit"] == 100
    assert rules.skill_attributes(HEAT_BARRIER) == [FLAME]
    assert rules.skill_attributes(FLAME_FIELD) == [FLAME]
    assert FLAME_FIELD in [a.get("skill_id") for a in drake()["actions"]]
    assert kaels_flame_rank() == 2
    assert flame_rate(2) == 100 and flame_rate(3) == 50


def flame_field_kinds(damage, kael):
    d = rules.enemy(drake()["id"])
    rank = kaels_flame_rank()
    out = set()
    for name, r in (("field", rank), ("shifted", rank + 1)):
        low, high = rules.skill_range(FLAME_FIELD, d, kael, flame_rate(r))
        if low <= damage <= high:
            out.add(name)
    return out


def test_heat_barrier_halves_the_flame_for_the_rest_of_the_battle(core):
    sess = boot(core)
    fight(sess, WARDEN)
    f = Fight(sess)
    f.wait("COMMAND")
    kael = rules.actor(KAEL)
    place = sorted(set(kael.skills) | {HEAT_BARRIER}).index(HEAT_BARRIER)
    acts = []
    for _ in range(9):
        if f.mode() == "END":
            break
        acts += f.play_turn([("skill", place)]).check().actions()
    g = Symbols(sess)["BA_PARTY_MAX"]
    d = rules.enemy(drake()["id"])
    barrier = False
    shifted = 0
    for a in acts:
        if a.who == 0:
            assert a.kind == "SKILL" and a.skill == HEAT_BARRIER, a
            barrier = True
            continue
        assert a.who == g, a
        if a.kind == "ATTACK":
            if a.damage is not None:
                low, high = rules.attack_range(d, kael)
                c_low, c_high = rules.attack_range(d, kael, critical=True)
                assert low <= a.damage <= high or \
                    c_low <= a.damage <= c_high, a
            continue
        assert a.kind == "SKILL" and a.skill == FLAME_FIELD, a
        damage = -a.effect
        assert a.lost[0] == min(damage, a.before[0]), a
        kinds = flame_field_kinds(damage, kael)
        assert kinds, "Flame Field did %d, which is neither rank" % damage
        if not barrier:
            assert kinds != {"shifted"}, (
                "%d is the shifted Flame Field before the barrier" % damage)
        else:
            assert kinds != {"field"}, (
                "%d is Flame Field at Kael's own rank, after the barrier"
                % damage)
            shifted += kinds == {"shifted"}
    assert barrier, "Kael never cast the barrier: %r" % acts
    assert shifted, "the case wants a shifted Flame Field: %r" % acts
