"""The turn-based battle: the HP, the damage, the turn order and where the
page goes on from.

**What it expects is RM2k's rules, not our model**: what is deterministic
in RM2k —the fighters' parameters, a skill's cost, a modifier's cap— is
**the exact number**, from `rules.py`; what rolls is read from the ROM's own
record of each action (`battle.Turn`) and held to RM2k's bookkeeping —an
attack that lands takes exactly its damage from its target and from nobody
else— and to the formula's range, ×3 for a critical, halved for a defender.
A range does not see an off-by-one inside it; how often a roll lands —the
hit, the 3 % critical— is only "it can happen".

The battles are the arena's, against the Sentry (troop 4), each started by
talking to a fighter, with the arena's team —Kael, Mira and Tobb, level 5—:

    the Sentry   both handlers and a branch for fleeing, with their boxes
    the Runner   fleeing ends the page; a win turns on 1351 after it
    the Brawler  the Champion, whom nobody beats; no fleeing at all, and
                 losing goes on
    the Squire   Pell, who knows no skill, leads Mira and Tobb

They were A Blurred Line's `tests/rpgmaker/test_battle.py`, against the
droid of its map 2 with the intro's party, until 2026-11-29. What it has
about the battle's audio, the items and the saved HP is still there.
"""

from battle import (Fight, check_attacks, check_turns, fight, fighters_of,
                    hp, in_battle, in_the_wram, play_frames, skill_id, sp,
                    talk, to_the_arena, until_it_happens, until_the_battle)
from rm2k_snes_harness import engine
from play import boot
import rules

KAEL, MIRA, TOBB = 7, 8, 9
PARTY = (KAEL, MIRA, TOBB)
SENTRY_TROOP = 4
# The fighters' columns in the arena's row.
SENTRY, BRAWLER, RUNNER, SQUIRE = 18, 16, 22, 14
PELL = 10
# The skills, in `src/db/skills.json`.
CLEAVE, MEND, WARD, WEAKEN, FIRESTORM = 6, 7, 8, 9, 10
# The switch the Runner turns on after a win.
AFTER_THE_RUNNER = 1351


def party():
    return [rules.actor(a) for a in PARTY]


def sentry():
    return rules.troop_enemies(SENTRY_TROOP)[0]


def sentry_fighters(sess):
    """The Sentry's battle's fighters by place, as RM2k builds them."""
    return fighters_of(sess, party(), [sentry()])


def sentry_slot(sess):
    return sess.symbol("BA_PARTY_MAX")


def at_the_sentry(core):
    sess = boot(core)
    fight(sess, SENTRY)
    return sess, Fight(sess)


# --- the HP and SP as state ------------------------------------------------

def test_the_team_starts_full(core):
    """`Game_Actor::Setup`: a new actor starts with the HP and SP of its
    level, not of level 1. Mira's SP are not her HP, so filling `FAR_SP`
    from the HP table would show."""
    sess = to_the_arena(boot(core))
    for actor in PARTY:
        hp_max, sp_max = rules.maxima(actor)
        assert rules.maxima(actor, 1) != (hp_max, sp_max), (
            "actor %d has the same HP and SP at its level as at 1: the case "
            "would not tell them apart" % actor)
        assert (hp(sess, actor), sp(sess, actor)) == (hp_max, sp_max), (
            "actor %d does not start with the HP and SP of its level" % actor)
    assert rules.maxima(MIRA)[0] != rules.maxima(MIRA)[1]


# --- the Sentry's battle ---------------------------------------------------

def test_the_sentry_battle_opens_with_its_troop(core):
    """The Sentry's `EnemyEncounter`: troop 4. The enemy's parameters come
    from the database and the party's from the curve at the level, RM2k's;
    the rest of this file's ranges are worked out from them."""
    sess, fight = at_the_sentry(core)
    assert fight.byte("BA_NACTORS") == 3
    for k, who in sentry_fighters(sess).items():
        assert fight.slot(k, "BA_HP") == who.hp_max, "the HP of %d" % k
        assert fight.slot(k, "BA_ATK") == who.attack, "the attack of %d" % k
        assert fight.slot(k, "BA_DEF") == who.defense, "the defense of %d" % k
        assert fight.slot(k, "BA_AGI") == who.agility, "the agility of %d" % k


def test_the_escape_chance_is_rm2ks(core):
    """`Scene_Battle::InitEscapeChance`, with the integer division of both
    sides."""
    sess, fight = at_the_sentry(core)
    fight.wait("COMMAND")
    assert fight.byte("BA_ESCAPE") == rules.escape_chance(party(), [sentry()])


def test_a_fallen_actor_counts_in_the_escape_chance(core):
    """`Game_Party_Base::GetAverageAgility` sums `GetBattlers`, which is every
    actor of the party, the fallen too —`GetActiveBattlers` is the one that
    skips them—, so a battle that starts with an actor at 0 HP averages its
    agility in. The fallen one is written in far RAM before talking to the
    Sentry, as a lost battle or a page leaves it; the one taken is the first
    whose agility moves the chance, so that leaving it out shows. Until
    2026-12-15 the console averaged only the living."""
    living = None
    for fallen in PARTY:
        others = [rules.actor(a) for a in PARTY if a != fallen]
        if (rules.escape_chance(others, [sentry()])
                != rules.escape_chance(party(), [sentry()])):
            living = others
            break
    assert living, "no actor of the team moves the chance: the case shows nothing"
    sess = to_the_arena(boot(core))
    sess.console.write_ram(
        in_the_wram(sess.symbol("FAR_HP")) + 2 * fallen, [0, 0])
    talk(sess, SENTRY)
    until_the_battle(sess)
    fight = Fight(sess)
    fight.wait("COMMAND")
    assert fight.combatant_hp(PARTY.index(fallen)) == 0, (
        "actor %d had to start the battle fallen" % fallen)
    assert fight.byte("BA_ESCAPE") == rules.escape_chance(party(), [sentry()]), (
        "the chance has to average the fallen actor in; %d is the living's"
        % rules.escape_chance(living, [sentry()]))


def test_the_whole_battle_keeps_rm2ks_books(core):
    """The three attack the Sentry until it falls, and every action the ROM
    records keeps RM2k's books —the damage leaves its target's HP and
    nobody else's, a fallen one does not act— and every hit is inside
    `atk / 2 - def / 4`'s variance, the critical's ×3 or halved for one
    defending, worked out from the database."""
    sess, fight = at_the_sentry(core)
    turns = check_turns(fight.play_out())
    hits = check_attacks(turns, sentry_fighters(sess))
    assert any(a.by_party for a, _ in hits) and any(
        not a.by_party for a, _ in hits), (
        "the case wants hits from both sides: %r" % turns)
    assert fight.mode() == "END"
    assert fight.byte("BA_RESULT") == engine.VICTORY
    assert fight.combatant_hp(sentry_slot(sess)) == 0


def test_the_battle_spends_no_tick(core):
    """`ticks` does not advance while the screen is shown: what is seen
    after a battle does not depend on how long it lasted."""
    sess, fight = at_the_sentry(core)
    fight.wait("COMMAND")
    before = sess.word("ticks")
    sess.console.run(240)
    assert sess.word("ticks") == before, \
        "the game's clock ran during the battle"


# --- the actors' critical --------------------------------------------------
#
# `Game_Actor::GetCriticalHitChance`: its own `1 / critical_hit_chance`, if
# the actor has `critical_hit`, plus the best `critical_hit` of its weapons;
# and `CalcCriticalHitChance` multiplies it by a hundred and truncates. **It
# is added in 32-bit float**, like easyrpg, and it does not give the
# integers it seems: with 25 it gives 3 and not 4. Tobb has 25.


def test_the_critical_formula_is_easyrpgs():
    actors = rules.section("actors")
    assert actors[TOBB]["critical_hit"] and \
        actors[TOBB]["critical_hit_chance"] == 25
    assert rules.critical(TOBB, [0] * 5) == 3
    for actor in PARTY:
        assert actors[actor]["critical_hit"], (
            "actor %d should have a critical: if not, the tests below tell "
            "nothing apart" % actor)


def test_each_actor_enters_the_battle_with_its_critical(core):
    sess, fight = at_the_sentry(core)
    fight.wait("COMMAND")
    for k, actor in enumerate(PARTY):
        from_rom = fight.slot(k, "BA_CRIT") & 0xFF
        assert from_rom == rules.critical(actor, [0] * 5), (
            "actor %d entered with a critical of %d and easyrpg gives it %d"
            % (actor, from_rom, rules.critical(actor, [0] * 5)))


def test_a_party_critical_triples_the_hit(core):
    """A critical hit by an actor: three times the damage, inside the
    tripled base's variance, and the books kept. The critical is a 3 %
    roll, so the ROM is tried with seed after seed from the first request
    for commands until one of the party lands one."""
    sess, fight = at_the_sentry(core)
    fight.wait("COMMAND")
    fighters = sentry_fighters(sess)

    def play():
        return check_turns(fight.play_out())

    def a_party_critical(turns):
        return [a for a, critical in check_attacks(turns, fighters)
                if critical and a.by_party]
    turns, seed = until_it_happens(sess, play, a_party_critical)
    for a in a_party_critical(turns):
        low, high = rules.attack_range(fighters[a.who], sentry(),
                                       critical=True)
        assert low <= a.damage <= high and a.lost[a.target] == min(
            a.damage, a.before[a.target]), (
            "seed %d: %r is not a critical's %d to %d" % (seed, a, low, high))


# --- the skills ------------------------------------------------------------
#
# easyrpg's `Game_BattleAlgorithm::Skill`: what a skill costs, what it
# switches and what a modifier is capped at are exact; what it does to HP
# is its formula's base and its `variance`, `rules.skill_range`, and the
# target's HP move by exactly what the ROM says it did.


def skill_acts(turns, who):
    return [a for t in turns for a in t.actions()
            if a.kind == "SKILL" and a.who == who]


def test_each_actor_knows_the_skills_of_its_level(core):
    """`actor_hab`, against `rules.battle_skills`: Kael Cleave and Weaken,
    learnt at 1 and 3; Mira Mend, and not Firestorm, which she learns at 9;
    Tobb Ward, learnt at 2. At level 1 Kael would know one and Tobb none."""
    expected = {KAEL: [CLEAVE, WEAKEN], MIRA: [MEND], TOBB: [WARD]}
    for actor, which in expected.items():
        assert rules.battle_skills(actor) == which, (
            "RM2k's rule says actor %d knows %r and the case %r"
            % (actor, rules.battle_skills(actor), which))
    assert rules.battle_skills(KAEL, 1) == [CLEAVE]
    assert rules.battle_skills(TOBB, 1) == []
    sess, fight = at_the_sentry(core)
    for k, actor in enumerate(PARTY):
        fight.wait("COMMAND")
        assert fight.byte("BA_ACTOR") == k
        fight.play_frames("down")
        fight.play_frames()
        fight.wait("SKILL")
        assert fight.byte("BA_SKILL_N") == len(expected[actor]), (
            "the ROM gave %d skills to actor %d and it knows %d"
            % (fight.byte("BA_SKILL_N"), actor, len(expected[actor])))
        listing = sess.console.ram(sess.symbol("BA_SKILL_LIST"),
                                   fight.byte("BA_SKILL_N"))
        numbers = [skill_id(sess, n) for n in listing]
        assert numbers == expected[actor], (
            "the ROM gave %r to actor %d" % (numbers, actor))
        fight.play_frames("b")
        fight.give_command(("defend",))
    fight.run_turn()


def test_a_damage_skill_does_its_formula_and_costs_its_sp(core):
    """Kael's Cleave against the Sentry, turn by turn: `CalcSkillEffect`
    —`power + physical_rate * atk / 20 + magical_rate * spi / 40` minus the
    target's defense and spirit—, the variance with the skill's `variance`,
    and the SP cost, deducted on executing it: exactly `sp_cost` per use.
    The other two defend, so only the skill hits the Sentry."""
    sess, fight = at_the_sentry(core)
    kael, target = rules.actor(KAEL), sentry()
    low, high = rules.skill_range(CLEAVE, kael, target)
    cost = rules.section("skills")[CLEAVE]["sp_cost"]
    turns = []
    for _ in range(3):
        turns.append(fight.play_turn(
            [("skill", 0, 0), ("defend",), ("defend",)]).check())
        if fight.mode() == "END":
            break
    check_attacks(turns, sentry_fighters(sess))
    used = skill_acts(turns, 0)
    assert used, "Kael never used the skill: the case measures nothing"
    for a in used:
        assert a.skill == CLEAVE
        assert low <= -a.effect <= high, (
            "Cleave did %d, and RM2k's range is %d to %d"
            % (-a.effect, low, high))
        assert a.lost == [min(-a.effect, a.before[k]) if k == a.target else 0
                          for k in range(len(a.before))], (
            "the Sentry has to lose what the skill did, and only it: %r" % a)
    assert fight.combatant_sp(0) == kael.sp_max - cost * len(used), (
        "Kael's SP: %d after %d uses of %d"
        % (fight.combatant_sp(0), len(used), cost))


def test_a_switch_skill_turns_on_its_switch(core):
    """`Skill::vExecute` with `type == switch`: Tobb's Ward turns on switch
    1350 and does nothing else —no damage— for its exact cost."""
    ward = rules.section("skills")[WARD]
    sess, fight = at_the_sentry(core)
    fight.wait("COMMAND")
    assert not sess.switch(ward["switch_id"]), \
        "the switch had to start off: if it were already on the case would " \
        "tell nothing apart"
    turn = fight.play_turn(
        [("defend",), ("defend",), ("skill", 0)]).check()
    assert sess.switch(ward["switch_id"]), \
        "Ward had to turn on switch %d" % ward["switch_id"]
    assert fight.combatant_sp(2) == rules.actor(TOBB).sp_max - ward["sp_cost"]
    used = skill_acts([turn], 2)
    assert len(used) == 1 and not any(used[0].lost), used
    assert fight.combatant_hp(sentry_slot(sess)) == sentry().hp_max


def test_a_healing_skill_targets_the_party(core):
    """Mira's Mend: `scope` ally. It is given to Kael after the Sentry has
    hit him, so that the healing has room to go in; without that `ChangeHp`
    caps it at the maximum and the case would not tell healing well apart
    from healing nothing. Turn 1 all defend; then Mira mends whoever is
    hurt."""
    sess, fight = at_the_sentry(core)
    mira = rules.actor(MIRA)
    for _ in range(8):
        hurt = [k for k, who in enumerate(party())
                if fight.combatant_hp(k) < who.hp_max]
        if hurt:
            break
        fight.play_turn([("defend",)] * 3).check()
    else:
        raise AssertionError("the Sentry hurt nobody in eight turns")
    k = hurt[0]
    target = party()[k]
    turn = fight.play_turn(
        [("defend",), ("skill", 0, k), ("defend",)]).check()
    low, high = rules.skill_range(MEND, mira, target)
    (used,) = skill_acts([turn], 1)
    assert low <= used.effect <= high, (
        "Mend healed %d, and RM2k's range is %d to %d"
        % (used.effect, low, high))
    assert used.hp[k] == min(target.hp_max, used.before[k] + used.effect), (
        "%d's HP went from %d to %d with a heal of %d"
        % (k, used.before[k], used.hp[k], used.effect))
    assert fight.combatant_sp(1) == mira.sp_max - \
        rules.section("skills")[MEND]["sp_cost"]


def test_a_skill_modifies_the_targets_parameters(core):
    """Kael's Weaken: lowers attack, defense and agility. The Sentry's
    **effective** parameter is RM2k's, `AdjustParam`: `clamp(base +
    modifier, 1, 999)`, with the lowering capped at half the base by
    `CanChangeAtkModifier`. Its 200 of power are more than half of each of
    the Sentry's, so the cap is what is left: exact."""
    sess, fight = at_the_sentry(core)
    target = sentry()
    low, _ = rules.skill_range(WEAKEN, rules.actor(KAEL), target)
    k = sentry_slot(sess)
    fight.play_turn([("skill", 1, 0), ("defend",), ("defend",)]).check()
    for name, field, value in (("attack", "BA_ATK", target.attack),
                               ("defense", "BA_DEF", target.defense),
                               ("agility", "BA_AGI", target.agility)):
        assert low >= value - value // 2, (
            "the case wants Weaken to reach the cap of the %s" % name)
        assert fight.slot(k, field) == value - value // 2, (
            "the Sentry's %s: the console %d and RM2k %d" % (
                name, fight.slot(k, field), value - value // 2))


# --- where the page goes on from -------------------------------------------

def boxes_until_the_page_ends(sess, limit=600):
    """A on every box, until the page is done: how many there were."""
    messages = 0
    for _ in range(limit):
        if sess.box_up():
            messages += 1
            sess.press("a")
        else:
            sess.advance()
        if messages and not sess.running_a_page():
            break
    return messages


def test_winning_goes_on_through_the_victory_handler(core):
    """`VictoryHandler`: Mira's and Tobb's two boxes. If the cursor went
    back to the next command instead of jumping to the handler, the page
    would end there and no box would be seen. And the HP with which the
    battle was left stay in the game."""
    sess, fight = at_the_sentry(core)
    check_turns(fight.play_out())
    remaining = [fight.combatant_hp(k) for k in range(len(PARTY))]
    fight.close()
    assert [hp(sess, a) for a in PARTY] == remaining, \
        "the battle's HP did not stay in the game"
    assert boxes_until_the_page_ends(sess) == 2, \
        "the VictoryHandler opens two boxes"
    assert sess.map_() == 37, "the battle returns to the arena"


def test_losing_goes_on_through_the_defeat_handler(core):
    """`DefeatHandler`: with `defeat_mode` 1 there is no Game Over, the page
    goes on with its one box. The Brawler's Champion fells one a turn;
    the team defends, so that nothing else happens."""
    sess = boot(core)
    fight(sess, BRAWLER)
    f = Fight(sess)
    for _ in range(12):
        f.wait("COMMAND") if f.mode() != "END" else None
        if f.mode() == "END":
            break
        alive = [k for k in range(3) if f.combatant_hp(k)]
        f.play_turn([("defend",)] * len(alive)).check()
    assert f.byte("BA_RESULT") == engine.DEFEAT, "nobody beats the Champion"
    f.close()
    assert boxes_until_the_page_ends(sess) == 1, \
        "the DefeatHandler opens one box"
    assert sess.map_() == 37, "and the game goes on in the arena"


def test_escaping_with_escape_mode_1_ends_the_page(core):
    """`escape_mode` 1 is "fleeing ends the page": `abort_on_escape` in
    easyrpg's `CommandEnemyEncounter`, which on returning from the battle
    calls `EndEventProcessing`. The Runner turns on 1351 after its battle;
    fleeing, 1351 stays off. The escape is forced with `BA_ESCAPE` at 100:
    the chance is RM2k's and the test does not want chance."""
    sess = boot(core)
    fight(sess, RUNNER)
    f = Fight(sess)
    f.wait("COMMAND")
    # Poked: fleeing is a roll, and what is tested is what comes after it.
    sess.console.write_ram(f.s["BA_ESCAPE"], [100])
    for _ in range(4):
        f.play_frames("down")
    assert f.byte("BA_COMMAND") == f.command("ESCAPE")
    f.play_frames()
    f.close()
    assert f.byte("BA_RESULT") == f.s["BA_ESCAPE_R"], \
        "the battle had to end by fleeing"
    sess.run(10)
    assert not sess.running_a_page(), "the page should have ended"
    assert not sess.switch(AFTER_THE_RUNNER), \
        "fleeing with escape_mode 1 ends the page: the command after does not run"


def test_escape_is_the_partys(core):
    """Escape, the fifth command, is the party's whoever chooses it: if it
    fails, what the ones before ordered is forgotten, the message comes out
    and the turn is only the Sentry's —`ProcessSceneActionEscape` with
    `eFailure`—. An addition of RPG Maker 2000 PLUS: in RM2k one flees from
    the menu before the commands. Kael attacks and Mira chooses Escape,
    with the chance at zero: Kael's attack must not happen."""
    sess, fight = at_the_sentry(core)
    fight.wait("COMMAND")
    before = fight.hps()
    fight.give_command(("attack", 0))
    fight.wait("COMMAND")
    assert fight.byte("BA_ACTOR") == 1
    # Poked: a failed escape is a roll.
    sess.console.write_ram(fight.s["BA_ESCAPE"], [0])
    for _ in range(4):
        fight.play_frames("down")
    assert fight.byte("BA_COMMAND") == fight.command("ESCAPE")
    fight.play_frames()
    assert fight.mode() == "MESSAGE"
    assert fight.byte("BA_MTYPE") == sess.symbol("BA_MSG_NO_FLED"), (
        "the failed escape's message goes before anyone acts")
    turn = fight.messages(before).check()
    assert fight.byte("BA_RESULT") != fight.s["BA_ESCAPE_R"]
    check_attacks([turn], sentry_fighters(sess))
    assert all(not a.by_party for a in turn.attacks()), (
        "only the Sentry acts in the turn of a failed escape: %r" % turn)
    assert fight.combatant_hp(sentry_slot(sess)) == sentry().hp_max, (
        "Kael's attack had to be lost with the escape")


def test_without_escape_there_is_no_escape(core):
    """A battle with `escape_mode` 0 does not let one flee —easyrpg's
    `args.allow_escape`—, and the fifth command is not there: the cursor
    does not go past Use Item. The Brawler's."""
    sess = boot(core)
    fight(sess, BRAWLER)
    f = Fight(sess)
    f.wait("COMMAND")
    for _ in range(6):
        f.play_frames("down")
    assert f.byte("BA_COMMAND") == f.command("USE")


def test_the_menu_goes_in_the_originals_order(core):
    """Attack / the skill / Defend / Use Item, and Escape fifth in the
    battles that can be fled from: an addition of RPG Maker 2000 PLUS. The
    cursor reaches the fifth and stops there, comes back, A on the skill
    opens its list and B closes it, with the cursor where it was."""
    sess, fight = at_the_sentry(core)
    fight.wait("COMMAND")
    for _ in range(4):
        fight.play_frames("down")
    assert fight.byte("BA_COMMAND") == fight.command("ESCAPE")
    fight.play_frames("down")
    assert fight.byte("BA_COMMAND") == fight.command("ESCAPE")
    for _ in range(3):
        fight.play_frames("up")
    assert fight.byte("BA_COMMAND") == fight.command("SKILL")
    fight.play_frames()
    assert fight.mode() == "SKILL", "A on the skill has to open its list"
    fight.play_frames("b")
    assert fight.mode() == "COMMAND", "and B has to go back to the menu"
    assert fight.byte("BA_COMMAND") == fight.command("SKILL")


# --- the averages ----------------------------------------------------------
#
# One hit's range is about ±20 % of the formula's base, wide enough to hide
# a formula that is off by a little. The mean of thirty hits narrows it to a
# few points: a hit's spread is uniform over the range, so the bound is
# three standard deviations of a mean of thirty around RM2k's mean. The
# ROM's generator is deterministic for a given play, so it is not flaky;
# the bound fails only if the formula's centre is wrong.

HITS = 30


def mean_bound(low, high, n):
    spread = ((high - low + 1) ** 2 - 1) / 12
    return (low + high) / 2, 3 * (spread / n) ** 0.5


def bench(sess, fight):
    """The bench between turns: the party full and the Sentry with HP no
    battle of thirty turns can take, written in their slots. Poked: it is
    what lets one battle give thirty hits."""
    s = fight.s
    for k, who in enumerate(party()):
        sess.console.write_ram(s["BA_ONE"] + k * s["BA_BYTES"],
                               [who.hp_max & 0xFF, who.hp_max >> 8])
        sess.console.write_ram(s["BA_ONE"] + k * s["BA_BYTES"] + s["BA_SP"],
                               [who.sp_max & 0xFF, who.sp_max >> 8])
    sess.console.write_ram(s["BA_ONE"] + sentry_slot(sess) * s["BA_BYTES"],
                           [0x30, 0x75])          # 30000


def test_the_attacks_average_rm2ks_formula(core):
    """Kael attacks the Sentry, the other two defend, until he has landed
    thirty hits that are not critical: their mean is within three standard
    deviations of `atk / 2 - def / 4`'s."""
    sess, fight = at_the_sentry(core)
    fighters = sentry_fighters(sess)
    low, high = rules.attack_range(fighters[0], sentry())
    damage = []
    for _ in range(3 * HITS):
        bench(sess, fight)
        turn = fight.play_turn([("attack", 0), ("defend",), ("defend",)])
        damage += [a.damage for a, critical in
                   check_attacks([turn.check()], fighters)
                   if a.who == 0 and not critical]
        if len(damage) >= HITS:
            break
    assert len(damage) >= HITS, "Kael landed %d hits" % len(damage)
    mean, bound = mean_bound(low, high, len(damage))
    got = sum(damage) / len(damage)
    assert abs(got - mean) <= bound, (
        "Kael's %d hits average %.1f, and RM2k's is %.1f ± %.1f"
        % (len(damage), got, mean, bound))


def test_a_skills_effect_averages_rm2ks_formula(core):
    """The same for a skill: Mira's Mend on Kael, thirty times, against
    `CalcSkillEffect`'s base —40 of power and 10 * spirit / 40, 17 of her
    70— and its variance. Kael is left at 1 HP before each, so no heal is
    capped."""
    sess, fight = at_the_sentry(core)
    mira, kael = rules.actor(MIRA), rules.actor(KAEL)
    low, high = rules.skill_range(MEND, mira, kael)
    s = fight.s
    effect = []
    for _ in range(HITS):
        bench(sess, fight)
        sess.console.write_ram(s["BA_ONE"], [1, 0])
        turn = fight.play_turn([("defend",), ("skill", 0, 0), ("defend",)])
        for a in skill_acts([turn.check()], 1):
            assert a.hp[0] == a.before[0] + a.effect, a
            effect.append(a.effect)
    assert len(effect) == HITS
    mean, bound = mean_bound(low, high, len(effect))
    got = sum(effect) / len(effect)
    assert abs(got - mean) <= bound, (
        "Mend's %d heals average %.1f, and RM2k's is %.1f ± %.1f"
        % (len(effect), got, mean, bound))


def test_an_actor_without_skills_does_not_open_the_list(core):
    """Pell knows no skill: its command stays grey, the same treatment the
    pause menu gives a command that leads nowhere, and the path the other
    three do not take. The case asks that Pell still know none."""
    assert not rules.battle_skills(PELL), \
        "Pell had to know none: if he knew one, this case does not tell apart"
    sess = boot(core)
    fight(sess, SQUIRE)
    f = Fight(sess)
    f.wait("COMMAND")
    assert f.byte("BA_ACTOR") == 0
    assert sess.party()[0] == PELL
    f.play_frames("down")
    assert f.byte("BA_COMMAND") == f.command("SKILL")
    f.play_frames()
    assert f.mode() == "COMMAND", \
        "without any skill, A must not lead anywhere"
    assert f.byte("BA_SKILL_N") == 0

