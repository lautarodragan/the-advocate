"""Using an item in battle: which ones the list offers, what each one does,
and whom it can be given to.

RM2k's rules are easyrpg's: `Game_Party::IsItemUsable` with the battle
open for the list, `Game_BattleAlgorithm::Item` for a medicine —`rate *
max / 100 + flat`, capped at what is missing—, `ko_only` for one that only
raises the fallen, and `Game_Actor::IsItemUsable` for whom. What is
expected is exact, from `rules.py`; the turns around it keep RM2k's books
(`battle.Turn`).

Each battle is the arena's Sentry, with what a fighter gives first:

    the Nurse      the team twenty HP short, three Potions and the Gate
                   Key, which the battle's list carries grey
    the Medic      Mira fallen, and two Elixirs
    the Alchemist  an Ether and a Spring Water, Kael at 10 SP, Mira at none
    the Herbalist  a Miracle Drop, Kael at 50 HP and 20 SP
    the Mechanic   Oil, which only Pell can drink

They were A Blurred Line's, in `tests/rpgmaker/test_battle.py`, with
its droid and the items a test page and the harness wrote, until
2026-11-29.
"""

from battle import (Fight, check_attacks, check_turns, exp_and_level, fight,
                    fighters_of, item, lines, wrap)
from rm2k_snes_harness import engine
from play import boot
import experience
import rules

KAEL, MIRA, TOBB = 7, 8, 9
PARTY = (KAEL, MIRA, TOBB)
SENTRY_TROOP = 4
NURSE, MEDIC, ALCHEMIST, HERBALIST, MECHANIC = 28, 30, 12, 10, 32
POTION, BREAD, KEY = 5, 6, 7
ELIXIR, ETHER, WATER, MIRACLE, OIL = 8, 9, 10, 11, 12


def party():
    return [rules.actor(a) for a in PARTY]


def sentry():
    return rules.troop_enemies(SENTRY_TROOP)[0]


def fighters(sess):
    return fighters_of(sess, party(), [sentry()])


def at(core, x):
    sess = boot(core)
    fight(sess, x)
    f = Fight(sess)
    f.wait("COMMAND")
    return sess, f


def use(fight, number, target):
    """The actor asking for commands uses item `number` on actor `target`,
    counting from the first of the party."""
    fight.wait("COMMAND")
    for _ in range(5):
        fight.play_frames("up")
    for _ in range(fight.command("USE")):
        fight.play_frames("down")
    fight.play_frames()
    fight.wait("ITEM")
    place = fight.item_place(number)
    for _ in range(place):
        fight.play_frames("right")
    assert fight.byte("BA_ITEM_SEL") == place
    fight.play_frames()
    fight.wait("ACTOR")
    for _ in range(3):
        fight.play_frames("up")
    for _ in range(target):
        fight.play_frames("down")
    assert fight.byte("BA_ITEM_TGT") == target, (
        "the whom cursor was left on %d and %d was being looked for"
        % (fight.byte("BA_ITEM_TGT"), target))
    fight.play_frames()


def open_the_list(fight):
    for _ in range(fight.command("USE")):
        fight.play_frames("down")
    fight.play_frames()


# --- the list and the potion ---------------------------------------------

def to_the_item(fight, number):
    """The list's cursor, from the first, to item `number`."""
    for _ in range(fight.item_place(number)):
        fight.play_frames("right")


def test_the_item_list_is_every_held_one(core):
    """`Window_Item` in battle: `CheckInclude` takes every item the party
    holds, and `CheckEnable` greys out what `Game_Party::IsItemUsable`
    rejects. The list the ROM builds going through the inventory, against
    the same rule in Python: the Potion white, the Gate Key and the Way Home
    grey. A on the Gate Key leaves the list open: if the ROM let an item
    that does not heal be chosen, the player could spend it for nothing.
    Until 2026-12-15 the list left the grey ones out."""
    sess, fight = at(core, NURSE)
    open_the_list(fight)
    assert fight.mode() == "ITEM", "A on `Use Item` opens the list"
    held = [n for n in sorted(rules.section("items")) if item(sess, n)]
    assert KEY in held, "the case set no unusable item: the grey shows nothing"
    expected = [(n, not rules.item_usable_in_battle(n)) for n in held]
    assert fight.items_listed() == expected, fight.items_listed()
    assert fight.items_usable() == [POTION]
    to_the_item(fight, KEY)
    fight.play_frames()
    assert fight.mode() == "ITEM", "A chose the grey Gate Key"
    assert item(sess, KEY), "the Gate Key was spent"


def test_using_a_potion_heals_what_rm2k_says(core):
    """`Game_BattleAlgorithm::Item`: `rate * hp_max / 100 + hp`, capped at
    what is missing. Kael twenty short and the Potion fifty: what has to
    remain is his maximum. The other two attack."""
    sess, fight = at(core, NURSE)
    before = fight.hps()
    potions = item(sess, POTION)
    open_the_list(fight)
    to_the_item(fight, POTION)
    fight.play_frames()
    assert fight.mode() == "ACTOR"
    fight.play_frames()               # on the first actor
    assert item(sess, POTION) == potions - 1, (
        "the potion is spent on choosing it, like in RM2k")
    fight.give_command(("attack", 0))
    fight.give_command(("attack", 0))
    turn = fight.messages(before).check()
    check_attacks([turn], fighters(sess))
    (used,) = [a for a in turn if a.kind == "ITEM"]
    kael = rules.actor(KAEL)
    assert rules.medicine_hp(POTION, kael.hp_max) == 50
    assert used.before[0] == kael.hp_max - 20
    assert used.hp[0] == kael.hp_max, (
        "the potion left Kael at %d from %d" % (used.hp[0], used.before[0]))
    assert [x for k, x in enumerate(used.lost) if k != 0] == \
        [0] * (len(used.lost) - 1), "the potion moved someone else's HP"


# --- raising a fallen one ------------------------------------------------

def test_the_elixir_revives_the_fallen_in_battle(core):
    """Mira enters fallen and Kael gives her an Elixir; Tobb attacks. The
    whom cursor **has to start on Mira**, the only one it is good for, and
    does not stop on a standing one; she gets up with exactly a quarter of
    her maximum, asks for commands from the second turn, and on winning
    earns the experience of the whole troop."""
    sess, fight = at(core, MEDIC)
    before = exp_and_level(sess, MIRA)
    assert fight.combatant_hp(1) == 0, "Mira had to enter fallen"
    assert rules.items_usable_in_battle([ELIXIR])
    elixirs = item(sess, ELIXIR)
    hps = fight.hps()
    open_the_list(fight)
    assert fight.mode() == "ITEM"
    assert fight.items_usable() == [ELIXIR]
    to_the_item(fight, ELIXIR)
    fight.play_frames()
    assert fight.mode() == "ACTOR", (
        "A on the elixir has to ask on whom, with a fallen one in the party")
    assert fight.byte("BA_ITEM_TGT") == 1, (
        "the cursor had to start on Mira, and it started on %d"
        % fight.byte("BA_ITEM_TGT"))
    fight.play_frames("down")
    fight.play_frames("up")
    assert fight.byte("BA_ITEM_TGT") == 1, (
        "the cursor does not stop on a standing one with an elixir")
    fight.play_frames()
    assert item(sess, ELIXIR) == elixirs - 1, "spent on choosing it"
    fight.give_command(("attack", 0))
    turns = [fight.messages(hps).check()]
    (raising,) = [a for a in turns[0] if a.kind == "ITEM"]
    raised = max(1, 25 * rules.actor(MIRA).hp_max // 100)
    assert raising.hp[1] == raised, (
        "the elixir raised Mira with %d and RM2k gives %d"
        % (raising.hp[1], raised))
    if fight.mode() != "END" and fight.combatant_hp(1):
        hps = fight.hps()
        fight.give_command(("attack", 0))
        assert fight.mode() == "COMMAND" and fight.byte("BA_ACTOR") == 1, (
            "after Kael the command had to be asked for by Mira, who got "
            "up: it is asked for by %d in mode %s"
            % (fight.byte("BA_ACTOR"), fight.mode()))
        fight.give_command(("attack", 0))
        fight.give_command(("attack", 0))
        turns.append(fight.messages(hps).check())
    turns += check_turns(fight.play_out())
    check_attacks(turns, fighters(sess))
    assert fight.byte("BA_RESULT") == engine.VICTORY
    assert fight.combatant_hp(1) > 0, (
        "the case needs Mira standing on winning: if not, it does not "
        "measure the experience")
    fight.close()
    earned = experience.troop_exp(SENTRY_TROOP)
    assert earned
    level, exp = experience.add_exp(experience.actor(MIRA), before[1],
                                    before[0], earned)
    assert exp_and_level(sess, MIRA) == (exp, level), (
        "Mira, raised, was left with %r and should earn the experience: %r"
        % (exp_and_level(sess, MIRA), (exp, level)))


def test_the_second_elixir_on_the_same_fallen_does_nothing(core):
    """Kael and Tobb each give Mira an Elixir in the same turn. On choosing,
    she is fallen for both; on executing, the first raises her and the
    second finds a standing one: `ko_only`, without effect, and spent
    anyway."""
    sess, fight = at(core, MEDIC)
    hps = fight.hps()
    for who in (0, 2):
        fight.wait("COMMAND")
        assert fight.byte("BA_ACTOR") == who
        for _ in range(5):
            fight.play_frames("up")
        open_the_list(fight)
        to_the_item(fight, ELIXIR)
        fight.play_frames()
        assert fight.mode() == "ACTOR"
        assert fight.byte("BA_ITEM_TGT") == 1, (
            "the cursor of %d had to start on Mira, fallen" % who)
        fight.play_frames()
    assert item(sess, ELIXIR) == 0, "both elixirs are spent on choosing them"
    turn = fight.messages(hps).check()
    first, second = [a for a in turn if a.kind == "ITEM"]
    raised = max(1, 25 * rules.actor(MIRA).hp_max // 100)
    assert first.hp[1] == raised, "the first elixir raises Mira"
    assert second.hp[1] == second.before[1], (
        "the second elixir must not heal the one the first raised: %r"
        % second)


# --- the items that restore SP -------------------------------------------
#
# From taro, on 2026-10-04: "no puedo usar items que recuperan SP en
# batalla". RM2k offers them: `Game_Party::IsItemUsable` in battle is any
# medicine that is not "only outside battle", and `Item::vExecute`
# restores `recover_sp_rate * sp_max / 100 + recover_sp`.

def test_the_list_offers_the_sp_medicines(core):
    """The Ether and the Spring Water, which heal no HP, are in the list."""
    assert rules.items_usable_in_battle([ETHER, WATER]) == [ETHER, WATER]
    sess, fight = at(core, ALCHEMIST)
    open_the_list(fight)
    assert fight.mode() == "ITEM", "A on `Use Item` did not open the list"
    assert fight.items_usable() == [ETHER, WATER], fight.items_listed()


def test_the_sp_medicines_restore_what_rm2k_says(core):
    """Kael gives himself the Ether with 10 SP, Mira the Water with none,
    and Tobb attacks: the exact number, and both spent on choosing them."""
    sess, fight = at(core, ALCHEMIST)
    hps = fight.hps()
    assert [fight.combatant_sp(k) for k in (0, 1)] == [10, 0]
    use(fight, ETHER, 0)
    assert item(sess, ETHER) == 0, "the ether is spent on choosing it"
    use(fight, WATER, 1)
    assert item(sess, WATER) == 0
    fight.give_command(("attack", 0))
    turn = fight.messages(hps).check()
    kael, mira, tobb = party()
    expected = [min(kael.sp_max, 10 + rules.medicine_sp(ETHER, kael.sp_max)),
                min(mira.sp_max, rules.medicine_sp(WATER, mira.sp_max)),
                tobb.sp_max]
    assert expected[:2] == [35, 12], expected
    from_rom = [fight.combatant_sp(k) for k in range(len(PARTY))]
    assert from_rom == expected, (
        "the console left %r SP and RM2k %r" % (from_rom, expected))
    check_attacks([turn], fighters(sess))


def until_the_message_of(sess, fight, kind, limit=1500):
    """Frames, without touching anything, until the battle shows a message
    of `kind`, and two more so it is composed."""
    for _ in range(limit):
        if (fight.mode() == "MESSAGE"
                and fight.byte("BA_MTYPE") == sess.symbol(kind)):
            sess.console.run(2)
            assert fight.byte("BA_MTYPE") == sess.symbol(kind)
            return
        sess.console.run(1)
    raise AssertionError("the battle showed no message of %s" % kind)


def test_the_miracle_drop_says_hp_then_sp(core):
    """The Miracle Drop restores all the HP and all the SP. RM2k writes both
    results one after the other —`ProcessBattleActionParamEffects`—: here
    two messages, the HP one and then the SP one, under the same using
    line. The terms are the database's, empty ones included."""
    sess, fight = at(core, HERBALIST)
    kael = rules.actor(KAEL)
    assert (fight.combatant_hp(0), fight.combatant_sp(0)) == (50, 20)
    hps = fight.hps()
    use(fight, MIRACLE, 0)
    fight.give_command(("defend",))
    fight.give_command(("defend",))
    terms = rules.terms()
    term = {k: terms.get(k, "")
            for k in ("health_points", "spirit_points", "hp_recovery",
                      "use_item")}
    used = "%s %s%s" % (kael.name, rules.section("items")[MIRACLE]["name"],
                        term["use_item"])
    until_the_message_of(sess, fight, "BA_MSG_ITEM")
    assert fight.combatant_hp(0) == kael.hp_max, "the drop heals 100 %"
    says = "%s %s %d%s" % (kael.name, term["health_points"],
                           fight.word(sess.symbol("BA_MHEAL")),
                           term["hp_recovery"])
    expected = wrap(used) + wrap(says)
    seen = lines(sess, engine.BA_MSG_ROW1, len(expected))
    assert [r.strip() for r in seen] == [r.strip() for r in expected], (
        "the screen says %r and RM2k %r" % (seen, expected))
    fight.play_frames()
    until_the_message_of(sess, fight, "BA_MSG_ITEM_SP")
    assert fight.word(sess.symbol("BA_MSP")) == kael.sp_max - 20
    says = "%s %s %d%s" % (kael.name, term["spirit_points"],
                           kael.sp_max - 20, term["hp_recovery"])
    expected = wrap(used) + wrap(says)
    seen = lines(sess, engine.BA_MSG_ROW1, len(expected))
    assert [r.strip() for r in seen] == [r.strip() for r in expected], (
        "the screen says %r and RM2k %r" % (seen, expected))
    fight.messages(hps).check()
    assert fight.combatant_sp(0) == kael.sp_max


def test_the_oil_is_no_use_to_the_team(core):
    """`Game_Actor::IsItemUsable` in battle: the Oil's `actor_set` leaves
    out Kael, Mira and Tobb, so the whom cursor has nowhere to stop and A
    does not leave the list —like an elixir without fallen ones—. RM2k
    lets it be chosen and spends it without effect: see
    `ba_item_usable_on`."""
    actor_set = rules.section("items")[OIL]["actor_set"]
    for actor in PARTY:
        assert not (actor - 1 < len(actor_set) and actor_set[actor - 1]), (
            "the case needs the oil to be no use to %d" % actor)
    sess, fight = at(core, MECHANIC)
    open_the_list(fight)
    assert fight.mode() == "ITEM"
    to_the_item(fight, OIL)
    fight.play_frames()
    assert fight.mode() == "ITEM", (
        "A on the oil asked on whom, and it is no use to anyone in the party")
    assert item(sess, OIL) == 1
