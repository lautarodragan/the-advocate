"""A special item casts its skill in battle.

RM2k's rule is easyrpg's: the battle's list offers a special item whose
skill the battle can cast —`Game_Party::IsItemUsable`, with the actor giving
the command, which its `actor_set` has to let use it—, and choosing it is
`Scene_Battle::AssignSkill` with the item: the skill's target by its scope,
its damage as if the actor cast it, and `Game_BattleAlgorithm::Skill`
spending the item and not the SP; its first message line is the item's,
`GetItemStartMessage2k`. See `item_skill_in_battle` in `rm2k-snes-battle`
and `ba_record_skill` in the runtime; until 2026-10-19 the list offered
only medicines.

The arena's Tinker hands out a Mending Draught —the skill Mend, on one
ally, which Tobb's `actor_set` leaves out— and two Firebombs —the skill
Blast, on one enemy—, leaves Mira at 1 HP with a `ChangeHP` that does not
kill, and calls the Sentry. What the ROM records of each action
(`battle.Turn`) keeps the books, and the item's hit or heal is inside
easyrpg's range; the SP and the item spent are exact.

It was A Blurred Line's, on its troop 114, a test page and Talan's HP
written to RAM, until 2026-11-30.
"""

from battle import (Fight, Symbols, Turn, check_attacks, fight, fighters_of,
                    in_the_rom, item)
from play import boot
import rules

KAEL, MIRA, TOBB = 7, 8, 9
PARTY = (KAEL, MIRA, TOBB)
TINKER = 7
SENTRY_TROOP = 4
DRAUGHT, FIREBOMB = 15, 16
# Their places in the list, which goes in item-number order.
DRAUGHT_PLACE, FIREBOMB_PLACE = 0, 1


def item_id(sess, k):
    """The RM2k number of the cartridge's item `k`, from `item_id`."""
    with open(sess.cartridge.rom, "rb") as file:
        rom = file.read()
    at = in_the_rom(Symbols(sess)["item_id"]) + 2 * k
    return rom[at] | (rom[at + 1] << 8)


def skill_of(number):
    return rules.section("items")[number]["skill_id"]


def test_the_database_is_what_it_says():
    items = rules.section("items")
    for number in (DRAUGHT, FIREBOMB):
        assert items[number]["type"] in ("special", 9), number
    skills = rules.section("skills")
    assert skills[skill_of(FIREBOMB)]["scope"] in ("enemy", 0)
    assert skills[skill_of(DRAUGHT)]["scope"] in ("ally", 3)
    assert not items[DRAUGHT]["actor_set"][TOBB - 1], "Tobb is left out"
    for who in PARTY:
        assert items[FIREBOMB]["actor_set"][who - 1], who
    assert rules.items_usable_in_battle([DRAUGHT, FIREBOMB]) == [
        DRAUGHT, FIREBOMB]


def at_the_tinker(core):
    sess = boot(core)
    fight(sess, TINKER)
    f = Fight(sess)
    f.wait("COMMAND")
    return sess, f


def open_the_items(f):
    f.wait("COMMAND")
    for _ in range(5):
        f.play_frames("up")
    for _ in range(f.command("USE")):
        f.play_frames("down")
    f.play_frames()
    return f.wait("ITEM")


def through_the_turn(f, before, limit=600):
    """`Fight.messages`, and the item of each message: `(turn, items)`."""
    acts, items, start = [], [], list(before)
    for _ in range(limit):
        if f.mode() in ("COMMAND", "END"):
            return Turn(acts, start).check(), items
        if f.mode() == "MESSAGE":
            acts.append(f.act(before))
            items.append(f.word(f.s["BA_MITEM"]))
            before = acts[-1].hp
        f.play_frames()
    raise AssertionError("the turn did not end")


def fighters(sess):
    return fighters_of(sess, [rules.actor(a) for a in PARTY],
                       rules.troop_enemies(SENTRY_TROOP))


def test_each_actor_sees_the_ones_it_can_use(core):
    """Kael's list has both; Tobb's, only the Firebomb: the Draught's
    `actor_set` leaves him out."""
    sess, f = at_the_tinker(core)
    open_the_items(f)
    listed = [item_id(sess, f.word(f.s["BA_ITEM_LIST"] + 2 * n))
              for n in range(f.byte("BA_ITEM_N"))]
    assert listed == [DRAUGHT, FIREBOMB], listed
    f.play_frames("b")
    f.wait("COMMAND")
    f.give_command(("defend",))     # Kael
    f.give_command(("defend",))     # Mira
    open_the_items(f)
    assert f.byte("BA_ITEM_N") == 1
    assert item_id(sess, f.word(f.s["BA_ITEM_LIST"])) == FIREBOMB


def test_a_firebomb_hits_as_its_skill_and_spends_no_sp(core):
    """Kael throws a Firebomb at the Sentry; the others defend. Its hit
    inside easyrpg's `CalcSkillEffect`, the Sentry's HP down by exactly
    that, Kael's SP as they were, one Firebomb less, and the item's line in
    the message."""
    sess, f = at_the_tinker(core)
    sp = f.combatant_sp(0)
    before = item(sess, FIREBOMB)
    hps = f.hps()
    f.give_command(("item", FIREBOMB_PLACE, 0))
    assert item(sess, FIREBOMB) == before - 1, (
        "the item is spent on choosing it, as a medicine")
    f.give_command(("defend",))
    f.give_command(("defend",))
    turn, items = through_the_turn(f, hps)
    check_attacks([turn], fighters(sess))
    assert f.combatant_sp(0) == sp, "the item's skill costs no SP"
    sentry = rules.troop_enemies(SENTRY_TROOP)[0]
    low, high = rules.skill_range(skill_of(FIREBOMB), rules.actor(KAEL),
                                  sentry)
    mine = [a for a in turn.actions() if a.who == 0]
    assert len(mine) == 1, turn
    g = Symbols(sess)["BA_PARTY_MAX"]
    assert low <= -mine[0].effect <= high and -mine[0].effect > 0, (
        "the Firebomb did %d, and the skill leaves %d to %d"
        % (-mine[0].effect, low, high))
    assert mine[0].lost[g] == min(-mine[0].effect, mine[0].before[g])
    first = [(a, k) for a, k in zip(turn, items) if a.who == 0][0]
    assert first[0].kind == "ITEM", turn
    assert item_id(sess, first[1]) == FIREBOMB


def test_a_draught_heals_an_ally_as_its_skill(core):
    """Mira at 1 HP, and Kael gives her the Draught: the heal inside the
    skill's range and capped at the maximum, and no SP."""
    sess, f = at_the_tinker(core)
    assert f.combatant_hp(1) == 1, "the Tinker leaves Mira at 1 HP"
    sp = f.combatant_sp(0)
    hps = f.hps()
    f.give_command(("item", DRAUGHT_PLACE, 1))
    assert item(sess, DRAUGHT) == 0
    f.give_command(("defend",))
    f.give_command(("defend",))
    turn, _ = through_the_turn(f, hps)
    check_attacks([turn], fighters(sess))
    assert f.combatant_sp(0) == sp
    target = rules.actor(MIRA)
    low, high = rules.skill_range(skill_of(DRAUGHT), rules.actor(KAEL),
                                  target)
    (heal,) = [a for a in turn.actions() if a.who == 0]
    assert low <= heal.effect <= high, (
        "the Draught healed %d, and the skill leaves %d to %d"
        % (heal.effect, low, high))
    assert heal.hp[1] == min(target.hp_max, heal.before[1] + heal.effect)
    assert heal.hp[1] > 1, "the Draught has to heal"
