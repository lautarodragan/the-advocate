"""What a skill did, written under its using lines.

RM2k's 2000 battle follows a skill's using lines with a line for each thing
it did on each target, one after the other in the same place
—`Scene_Battle_Rpg2k`'s `ProcessBattleActionDamage` and
`ProcessBattleActionParamEffects`—, or the failure's if it did nothing:
`<target> <n><damaged>`, `<target> <HP> <n><recovered>`, `<target> <Attack>
<n><lowered>` and the condition's, with the database's terms. A special
item that casts a skill does the same under the item's line. Until
2026-10-20 the console wrote the using lines and nothing after them.

**The lines are RM2k's**: written here with the terms as
`game_message_terms.cpp` puts them together, one message each, in order,
under the same using lines; where the number rolls —a damage, a heal— the
one the console shows has to be inside the skill's range
(`rules.skill_range`), and where it does not —a lowering capped at half
the parameter— it is exact.

At the arena: Mira's Fire Bolt on the Smith's Golem, with the golden of
that message; the Tinker's Firebomb and Mending Draught, under the item's
line; and the Lamplighter's Wisp, which has 1 HP: Kael's Hex lowers its
attack, defense and agility —capped at half, so exact— and dazes it, a
roll; and Mira's Searing Bolt, which would lower its agility too, kills it:
"If target will be killed, no further affects are applied", so
`vExecute` returns after the damage, and only its line is written.

It was A Blurred Line's, at its Junkbot, its droid, test pages and a copy
of its cartridge patched so a skill lowered the agility, until 2026-11-30.
"""

from rm2k_snes_harness import golden

from battle import Fight, Symbols, fight, held, until_it_happens, wrap
from play import boot
import rules

KAEL, MIRA, TOBB = 7, 8, 9
SMITH, TINKER, LAMPLIGHTER = 3, 7, 33
GOLEM_TROOP, SENTRY_TROOP, WISP_TROOP = 7, 4, 10
FIRE_BOLT, SEARING_BOLT, HEX = 25, 27, 28
DRAUGHT, FIREBOMB = 15, 16
DAZE = 3


def term(name):
    return rules.terms().get(name, "")


def is_actor(name):
    return name in {a["name"] for a in rules.section("actors").values()}


def result_line(skill, target, what, number):
    """A line of what a skill did on `target`, as `game_message_terms.cpp`
    puts it together with RM2k 2000's terms."""
    points = {"hp": "health_points", "sp": "spirit_points"}
    if what == "inflicted":
        state = rules.section("states")[number]
        side = "actor" if is_actor(target) else "enemy"
        return target + state["message_" + side]
    if what == "damage":
        side = "actor" if is_actor(target) else "enemy"
        if number == 0:
            return target + term(side + "_undamaged")
        return "%s %d%s" % (target, number, term(side + "_damaged"))
    if what in points and number > 0:
        return "%s %s %d%s" % (target, term(points[what]), number,
                               term("hp_recovery"))
    label = term(points[what]) if what in points else term(what)
    change = "parameter_increase" if number > 0 else "parameter_decrease"
    return "%s %s %d%s" % (target, label, abs(number), term(change))


def using_lines(who, skill=None, item=None):
    if item is not None:
        return wrap("%s %s%s" % (who, rules.section("items")[item]["name"],
                                 term("use_item")))
    s = rules.section("skills")[skill]
    out = wrap(who + s["using_message1"])
    return out + (wrap(s["using_message2"]) if s["using_message2"] else [])


def message(who, skill, target, what, number, item=None):
    line = result_line(skill, target, what, number)
    above = using_lines(who, skill=skill, item=item)
    return [r.strip() for r in above + wrap(line) if r.strip()]


def through_the_turn(sess, f, golden_of=None, core=None, limit=4000):
    """Passes the turn pressing A, until it asks for commands again or ends.
    Returns each result message the console showed, its rows without the
    empty ones. With `golden_of`, the golden of that name of the first."""
    seen = []
    shown, frames = None, 0
    for n in range(limit):
        if f.mode() in ("COMMAND", "END"):
            return seen
        which = (f.far_byte("ba_res_i")
                 if f.mode() == "MESSAGE" and f.far_byte("ba_res_show")
                 else None)
        if which != shown:
            shown, frames = which, 0
        press = n % 6 < 2
        if which is not None and frames <= 12:
            press = False
            frames += 1
            if frames == 12:            # let it finish being written
                seen.append([r.strip() for r in f.message_rows()
                             if r.strip()])
                if golden_of:
                    golden(golden_of, sess.image(), core)
                    golden_of = None
        sess.console.hold(*(("a",) if press else ()))
        sess.console.run(1)
    raise AssertionError("the turn did not end")


def says_one_of(seen, build, low, high):
    for n in range(low, high + 1):
        if build(n) == seen:
            return n
    raise AssertionError("the console showed %r, which is no number from %d "
                         "to %d: %r" % (seen, low, high, build(low)))


def at(core, x):
    sess = boot(core)
    fight(sess, x)
    f = Fight(sess)
    f.wait("COMMAND")
    return sess, f


def place(actor, skill):
    return sorted(set(rules.actor(actor).skills) | {skill}).index(skill)


def enemy_of(troop):
    return rules.troop_enemies(troop)[0]


def rate_on(skill, troop):
    ranks = rules.section("enemies")[enemy_of(troop).number].get(
        "attribute_ranks") or []
    return max([rules.attribute_rate(a, ranks)
                for a in rules.skill_attributes(skill)] or [100])


def test_fire_bolt_says_its_damage(core):
    """Mira's Fire Bolt on the Golem, the other two defending: the using
    line and `Golem <n> damage.` under it, `n` inside its range through the
    Golem's Flame. Its golden is that message."""
    sess, f = at(core, SMITH)
    f.give_command(("defend",))
    f.give_command(("skill", place(MIRA, FIRE_BOLT), 0))
    f.give_command(("defend",))
    seen = through_the_turn(sess, f, golden_of="battle-skill-damage",
                            core=core)
    mira, golem = rules.actor(MIRA), enemy_of(GOLEM_TROOP)
    low, high = rules.skill_range(FIRE_BOLT, mira, golem,
                                  rate_on(FIRE_BOLT, GOLEM_TROOP))
    assert len(seen) == 1, seen
    says_one_of(seen[0], lambda n: message(
        mira.name, FIRE_BOLT, golem.name, "damage", n), low, high)


def test_a_firebomb_says_its_damage_under_the_items_line(core):
    sess, f = at(core, TINKER)
    f.give_command(("item", held(FIREBOMB), 0))
    f.give_command(("defend",))
    f.give_command(("defend",))
    seen = through_the_turn(sess, f)
    skill = rules.section("items")[FIREBOMB]["skill_id"]
    kael, sentry = rules.actor(KAEL), enemy_of(SENTRY_TROOP)
    low, high = rules.skill_range(skill, kael, sentry)
    assert len(seen) == 1, seen
    says_one_of(seen[0], lambda n: message(
        kael.name, skill, sentry.name, "damage", n, item=FIREBOMB), low, high)


def test_a_draught_says_what_it_recovered_under_the_items_line(core):
    """Kael's Mending Draught on Mira, at 1 HP: the item's line, and what
    it recovered under it, inside Mend's range."""
    sess, f = at(core, TINKER)
    f.give_command(("item", held(DRAUGHT), 1))
    f.give_command(("defend",))
    f.give_command(("defend",))
    seen = through_the_turn(sess, f)
    skill = rules.section("items")[DRAUGHT]["skill_id"]
    kael, mira = rules.actor(KAEL), rules.actor(MIRA)
    low, high = rules.skill_range(skill, kael, mira)
    high = min(high, mira.hp_max - 1)
    assert len(seen) == 1, seen
    says_one_of(seen[0], lambda n: message(
        kael.name, skill, mira.name, "hp", n, item=DRAUGHT), low, high)


def test_hex_says_each_parameter_it_lowers(core):
    """Kael's Hex on the Wisp lowers its attack, defense and agility —each
    capped at half the Wisp's, so exact— and dazes it, a roll: four
    messages, each its line under the same using line. The ROM is tried
    with seed after seed until the daze takes hold, and every try says the
    three lowerings."""
    sess, f = at(core, LAMPLIGHTER)
    kael, wisp = rules.actor(KAEL), enemy_of(WISP_TROOP)
    lowered = [message(kael.name, HEX, wisp.name, what, -(value // 2))
               for what, value in (("attack", wisp.attack),
                                   ("defense", wisp.defense),
                                   ("agility", wisp.agility))]
    dazed = message(kael.name, HEX, wisp.name, "inflicted", DAZE)

    def play():
        f.give_command(("skill", place(KAEL, HEX), 0))
        f.give_command(("defend",))
        f.give_command(("defend",))
        seen = through_the_turn(sess, f)
        assert seen[:3] == lowered, (
            "the console showed %r and RM2k says %r" % (seen[:3], lowered))
        return seen
    seen, _ = until_it_happens(sess, play, lambda seen: len(seen) > 3)
    assert seen == lowered + [dazed], seen


def test_a_kill_lowers_nothing_after_it(core):
    """Mira's Searing Bolt, which lowers the agility too, on the Wisp's 1
    HP: `vExecute` returns after the damage, so it neither rolls nor lowers
    the agility. What the console shows is the damage's line alone, its
    number in range, and the dead Wisp's agility modifier stays at zero.
    Until 2026-10-20 the console still rolled and lowered it."""
    sess, f = at(core, LAMPLIGHTER)
    s = Symbols(sess)
    slot = s["BA_ONE"] + s["BA_PARTY_MAX"] * s["BA_BYTES"]
    f.give_command(("defend",))
    f.give_command(("skill", place(MIRA, SEARING_BOLT), 0))
    f.give_command(("defend",))
    seen = through_the_turn(sess, f)
    assert f.word(slot) == 0, "the console's Wisp did not die"
    agility = f.word(slot + s["BA_MAGI"])
    agility -= 0x10000 if agility & 0x8000 else 0
    assert agility == 0, (
        "the console lowered the dead Wisp's agility by %d" % -agility)
    mira, wisp = rules.actor(MIRA), enemy_of(WISP_TROOP)
    low, high = rules.skill_range(SEARING_BOLT, mira, wisp)
    assert len(seen) == 1, "the kill's damage line alone: %r" % seen
    says_one_of(seen[0], lambda n: message(
        mira.name, SEARING_BOLT, wisp.name, "damage", n), low, high)
