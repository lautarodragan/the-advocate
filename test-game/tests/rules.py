"""RPG Maker 2000's battle rules, read from the database: what the battle
tests expect of the console.

**Every rule is easyrpg-player's**, and each says where it comes from; the
numbers are the test game's dump, the one its last build converted
(`Cartridge.dump`). None is asked of the converter or of
`rm2k-snes-battle`: a test that took what it expects from our own code
would check our code against itself.

**What is deterministic in RM2k is exact here** —the fighters' parameters,
a medicine's heal, the SP a skill costs, the experience, the gold, which
items a list offers—; **what rolls is a range** —`VarianceAdjustEffect`'s
bounds around the formula's base—. Which hits land, the critical and the
order of the turn are the console's to roll; the tests read them from the
ROM's own record of each action (`battle.Turn`).

It was A Blurred Line's `tests/harness/rules.py`, in the ports, until its
battle tests moved here on 2026-11-29: the same rules, over this game's
dump.
"""

import functools
import json
import os
import struct

from rm2k_snes_harness import cartridge

# `MaxStatBaseValue()`, `MaxHpValue()` and `MaxSpValue()` of RM2k:
# `game_battler.cpp` and `game_actor.cpp`.
PARAM_MAX = 999
HP_MAX = 999
SP_MAX = 999
# `lcf::rpg::Item::Type`, `rpg::Skill::Type` and `rpg::Skill::Scope`, by the
# names the dump writes them with: liblcf's.
ITEM_WEAPON, ITEM_MEDICINE, ITEM_SPECIAL = "weapon", "medicine", "special"
SKILL_NORMAL, SKILL_SWITCH = "normal", "switch"
SCOPE_ENEMY, SCOPE_ENEMIES, SCOPE_SELF, SCOPE_ALLY, SCOPE_PARTY = (
    "enemy", "enemies", "self", "ally", "party")
# The variance a normal attack rolls with: `CalcNormalAttackEffect`.
ATTACK_VARIANCE = 4


@functools.lru_cache(maxsize=None)
def section(name):
    """A list section of the dump, `{id: element}`: the resolved view, with
    the format's defaults already applied."""
    with open(os.path.join(cartridge().dump, "db", name + ".json"),
              encoding="utf-8") as file:
        return {e["id"]: e for e in json.load(file)}


@functools.lru_cache(maxsize=None)
def terms():
    with open(os.path.join(cartridge().dump, "db", "terms.json"),
              encoding="utf-8") as file:
        return json.load(file)


def _clamp(n, low, high):
    return max(low, min(high, n))


# --- the fighters ------------------------------------------------------------

class Fighter:
    """An actor or an enemy as a battle starts with it: `hp_max`, `sp_max`,
    `attack`, `defense`, `spirit`, `agility`, and for an actor its `level`,
    `equipment`, `skills` —the ones the battle offers— and `critical`."""

    def __init__(self, **fields):
        self.__dict__.update(fields)

    def __repr__(self):
        return "Fighter(%s)" % ", ".join(
            "%s=%r" % kv for kv in sorted(self.__dict__.items()))


def _curve(actor, name, level):
    """`lcf::ReaderUtil::GetElement(parameters.<name>, level)`: from 1."""
    values = actor["parameters"][name]
    return values[level - 1] if 0 < level <= len(values) else 0


def actor(number, level=None, equipment=None):
    """Actor `number` of the LDB at `level` —without it, its starting one—
    wearing `equipment` —weapon, shield, armor, helmet and accessory, by
    item number; without it, the starting one—: `Game_Actor::GetBaseMaxHp`,
    `GetBaseMaxSp`, `GetBaseAtk` and its siblings, the curve at the level
    plus what each piece adds, clamped."""
    a = section("actors")[number]
    level = level or a["initial_level"] or 1
    if equipment is None:
        e = a["initial_equipment"]
        equipment = [e["weapon_id"], e["shield_id"], e["armor_id"],
                     e["helmet_id"], e["accessory_id"]]
    items = section("items")
    worn = [items[n] for n in equipment if n in items]
    params = {}
    for name, points in (("attack", "atk_points1"), ("defense", "def_points1"),
                         ("spirit", "spi_points1"),
                         ("agility", "agi_points1")):
        params[name] = _clamp(_curve(a, name, level)
                              + sum(i[points] for i in worn), 1, PARAM_MAX)
    return Fighter(number=number, name=a["name"], level=level,
                   equipment=list(equipment),
                   hp_max=_clamp(_curve(a, "maxhp", level), 1, HP_MAX),
                   sp_max=_clamp(_curve(a, "maxsp", level), 0, SP_MAX),
                   skills=battle_skills(number, level),
                   critical=critical(number, equipment),
                   weapon_sp=weapon_sp(equipment), **params)


def enemy(number):
    """Enemy `number` of the LDB: its parameters as written, which
    `Game_Enemy` reads without curve or equipment."""
    e = section("enemies")[number]
    return Fighter(number=number, name=e["name"],
                   hp_max=e["max_hp"], sp_max=e["max_sp"],
                   attack=e["attack"], defense=e["defense"],
                   spirit=e["spirit"], agility=e["agility"],
                   exp=e["exp"], gold=e["gold"])


def troop_enemies(troop):
    """The enemies of troop `troop`, in its order."""
    return [enemy(m["enemy_id"]) for m in
            sorted(section("troops")[troop]["members"], key=lambda m: m["id"])]


def maxima(number, level=None):
    """Actor `number`'s maximum HP and SP at `level`, its starting one
    without it."""
    a = actor(number, level)
    return a.hp_max, a.sp_max


def learned_skills(number, level=None):
    """`Game_Actor::LearnLevelSkills` up to `level`: every skill its list
    teaches at that level or below, sorted as `LearnSkill` keeps them."""
    a = section("actors")[number]
    level = level or a["initial_level"] or 1
    return sorted({s["skill_id"] for s in a["skills"] if s["level"] <= level})


def battle_skills(number, level=None):
    """The skills the battle menu offers the actor, in its order: the
    learnt ones of type `normal` or `switch` —RM2k3's `subskill`, and
    `teleport` and `escape`, which this battle does not do, drop out— with a
    cost of two digits, which is what the list writes. What the menu lists,
    not whether one may be chosen: a map-only switch skill is listed grey."""
    skills = section("skills")
    return [s for s in learned_skills(number, level)
            if s in skills and skills[s]["type"] in (SKILL_NORMAL, SKILL_SWITCH)
            and skills[s]["sp_cost"] < 100]


def _f32(x):
    return struct.unpack("<f", struct.pack("<f", x))[0]


def critical(number, equipment):
    """The actor's critical hit chance, in percent: `GetCriticalHitChance`
    in single precision —its own `1 / critical_hit_chance` if it has
    `critical_hit`, plus the best `critical_hit` of its weapons— and
    `CalcCriticalHitChance`'s `* 100.0` truncated. In float it is not the
    integer it looks like: 1/25 is 3 %, not 4."""
    a = section("actors")[number]
    items = section("items")
    own = (_f32(1.0 / _f32(a["critical_hit_chance"] or 30))
           if a["critical_hit"] else 0.0)
    extra = 0.0
    for n in equipment:
        if n in items and items[n]["type"] == ITEM_WEAPON:
            extra = max(extra, float(items[n]["critical_hit"]))
    return int(_f32(own + _f32(extra / 100.0)) * 100.0)


def weapon_sp(equipment):
    """`Game_Actor::CalculateWeaponSpCost`: the first slot's weapon's
    `sp_cost`."""
    items = section("items")
    weapon = equipment[0] if equipment else 0
    if weapon in items and items[weapon]["type"] == ITEM_WEAPON:
        return items[weapon]["sp_cost"]
    return 0


def escape_chance(party, enemies):
    """`Scene_Battle::InitEscapeChance`: 150 minus the enemies' average
    agility over the party's, in percent and rounded, clamped to 0..100;
    each average an integer division (`GetAverageAgility`)."""
    enemy_agi = sum(e.agility for e in enemies) // len(enemies)
    actor_agi = sum(a.agility for a in party) // len(party)
    ratio = 100.0 * enemy_agi / actor_agi
    rounded = int(ratio + 0.5)          # `Utils::RoundTo`, of a positive
    return _clamp(150 - rounded, 0, 100)


# --- what a hit does ---------------------------------------------------------

def variance(base, var):
    """`VarianceAdjustEffect`'s bounds: `adj = max(1, var * base / 10)`,
    and `base + rand(0, adj) - adj / 2`. RM2k 2000 rolls it on a base of 0
    too (`Player::IsLegacy()`), so a hit that does nothing does 0 or 1 —see
    [the draft](https://github.com/lautarodragan/the-advocate-work/blob/main/tasks/a-hit-that-does-nothing-does-1-half-the-time-in-rm2k.md)—:
    the range holds both."""
    if var <= 0:
        return base, base
    adjust = max(1, var * base // 10)
    return base - adjust // 2, base + adjust - adjust // 2


def attribute_rate(attribute, ranks):
    """`GetAttributeRateModifier`: the attribute's rate at the target's rank
    in it —`a_rate` to `e_rate`; `C` for one the list does not reach—."""
    a = section("attributes")[attribute]
    rank = ranks[attribute - 1] if attribute - 1 < len(ranks) else 2
    return a["abcde"[_clamp(rank, 0, 4)] + "_rate"]


def attack_base(attacker, target, rate=100):
    """`CalcNormalAttackEffect` before the critical and the variance:
    `max(0, atk / 2 - def / 4)`, through the weapon's attribute rate."""
    return max(0, attacker.attack // 2 - target.defense // 4) * rate // 100


def attack_range(attacker, target, rate=100, critical=False,
                 defending=False):
    """What a normal attack that lands can do: the base, times 3 if
    critical, the variance at 4, and halved for a defender
    (`AdjustDamageForDefend`, after the variance)."""
    base = attack_base(attacker, target, rate) * (3 if critical else 1)
    low, high = variance(base, ATTACK_VARIANCE)
    if defending:
        low, high = low // 2, high // 2
    return low, high


def skill_base(skill, user, target, rate=100):
    """`CalcSkillEffect` before the variance: `power + phys * atk / 20 +
    mag * spi / 40`, and against an enemy of the user's —one the skill
    targets— minus `phys * def / 40 + mag * spi / 80`; never below 0, then
    through the attribute rate."""
    s = section("skills")[skill]
    effect = (s["power"] + s["physical_rate"] * user.attack // 20
              + s["magical_rate"] * user.spirit // 40)
    if s["scope"] in (SCOPE_ENEMY, SCOPE_ENEMIES) and not s["ignore_defense"]:
        effect -= (s["physical_rate"] * target.defense // 40
                   + s["magical_rate"] * target.spirit // 80)
    return max(0, effect) * rate // 100


def skill_range(skill, user, target, rate=100):
    """What a skill's effect is on one target: its base and its own
    variance. A defender takes half of a damaging one, but after this:
    the ROM records the effect before the halving (`BA_MEFFECT`), and the
    HP lose the half."""
    s = section("skills")[skill]
    return variance(skill_base(skill, user, target, rate), s["variance"])


def skill_attributes(skill):
    """The attributes a skill carries, by number."""
    return [i + 1 for i, on in
            enumerate(section("skills")[skill]["attribute_effects"]) if on]


def medicine_hp(item, hp_max):
    """`Game_BattleAlgorithm::Item` and `Game_Battler::UseItem`: what a
    medicine heals of a maximum, `recover_hp_rate * max / 100 +
    recover_hp`, before the cap."""
    i = section("items")[item]
    return i["recover_hp_rate"] * hp_max // 100 + i["recover_hp"]


def medicine_sp(item, sp_max):
    i = section("items")[item]
    return i["recover_sp_rate"] * sp_max // 100 + i["recover_sp"]


# --- the lists ---------------------------------------------------------------

def _revives(item):
    return bool(item["state_set"][:1] and item["state_set"][0])


def skill_usable_in_battle(skill):
    """`Algo::IsSkillUsable` in battle: a `normal` skill always, a
    `switch` one with `occasion_battle`, the rest never."""
    s = section("skills")[skill]
    return (s["type"] == SKILL_NORMAL
            or (s["type"] == SKILL_SWITCH and s["occasion_battle"]))


def item_usable_in_battle(number):
    """Whether item `number` goes in the battle's list: `Game_Party::
    IsItemUsable` with the battle open. A medicine not marked "only outside
    battle" (`occasion_field1`) —here, one that heals HP or SP or removes a
    condition other than death, and of the `ko_only` ones those that
    revive: RM2k lists one that does nothing too, and one that only revives
    with no HP, which this battle leaves out, as it always did—; or a
    special item whose skill the battle may cast."""
    items = section("items")
    if number not in items:
        return False
    i = items[number]
    if i["type"] == ITEM_MEDICINE:
        return (not i["occasion_field1"]
                and bool(i["recover_hp"] or i["recover_hp_rate"]
                         or i["recover_sp"] or i["recover_sp_rate"]
                         or any(i["state_set"][1:]))
                and (_revives(i) or not i["ko_only"]))
    if i["type"] == ITEM_SPECIAL:
        return (i["skill_id"] in section("skills")
                and skill_usable_in_battle(i["skill_id"]))
    return False


def items_usable_in_battle(numbers):
    return [n for n in numbers if item_usable_in_battle(n)]


def troop_gold(troop):
    """`Game_EnemyParty::GetMoney`: every member's `gold`."""
    return sum(e.gold for e in troop_enemies(troop))


def enemy_actions(number):
    """What enemy `number` may choose on its turn, as `(rating, skill)`
    —`None` the basic attack—: easyrpg's `SelectEnemyAiActionRpgRtCompat`
    takes the actions whose condition holds, and **of those, one rated 10
    or more below the best weighs nothing**, so it is never chosen. Only
    the "always" condition, without switches, the attack and the `normal`
    skills: the rest is not this battle's. A skill no target would feel
    (`IsSkillEffectiveOnAnyTarget`) weighs nothing too, which this does not
    look at."""
    acts = []
    for a in sorted(section("enemies")[number]["actions"],
                    key=lambda a: a["id"]):
        if a["condition_type"] != "always" or a["switch_on"] or a["switch_off"]:
            continue
        if a["kind"] == "basic" and a["basic"] == "attack":
            acts.append((a["rating"], None))
        elif (a["kind"] == "skill" and a["skill_id"] in section("skills")
              and section("skills")[a["skill_id"]]["type"] == SKILL_NORMAL):
            acts.append((a["rating"], a["skill_id"]))
    if not acts:
        return [(0, None)]
    # `pr = max(0, pr - max_prio + 10)` for each `pr > 0`.
    best = max(r for r, _ in acts)
    return [(r, s) for r, s in acts if r > 0 and r > best - 10]
