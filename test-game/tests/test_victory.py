"""What the victory gives and tells: the experience, the gold, the items and
one page per actor that levelled up.

`ProcessSceneActionVictory` of `Scene_Battle_Rpg2k`: the first message is
the victory term, the experience, the gold and a line per item the enemies
dropped, four lines per page; after that each actor that levelled up has
its own, with its level line and one per skill learned. Here they go in the
message window, the strip at the bottom —see `battle_victory.s`—.

It is not compared against a golden but **against the text**, read from
the screen's text layer: RM2k's lines, built from the database's terms as
`game_message_terms.cpp` builds them (`battle.victory_lines` and
`level_lines`), each line starting a row, its words in order, each row
fitting the window and four to a page (`battle.says_pages`).

The annex's fighters:

    the Sentry's  at the arena: its 20 experience lift nobody
    the Assessor  Kael at level 10, Mira at 9, Tobb 5 short of 6, with
                  `ChangeExp`; the Gem's 610: Tobb up three, learning a
                  skill a level, Mira up one, learning nothing, Kael not
    the Mentor    Tobb alone, and the Hoard's 2219: up six, six skills,
                  over two pages
    the Looter    three Marauders of 1 HP, 95 gold each and a 35 %
                  Draught: the loot is a roll, tried seed by seed
    the Hoarder   the same with 99 Draughts carried: the cap

They were A Blurred Line's, at its droid and its Marauders with the
experience and the enemies' HP written to RAM, until 2026-11-30.
"""

from battle import (Fight, check_turns, fight, level_lines, pages,
                    says_pages, talk, to_the_annex, until_it_happens,
                    until_the_battle, victory_lines, item)
from play import boot, playing
from rm2k_snes_harness import engine
import experience
import rules

KAEL, MIRA, TOBB = 7, 8, 9
SENTRY_X = 18
ASSESSOR, MENTOR, LOOTER, HOARDER = 12, 10, 32, 34
SENTRY_TROOP, GEM, HOARD, MARAUDERS = 4, 19, 20, 21
DRAUGHT = 19


def at_the_annex(core, x):
    sess = boot(core)
    to_the_annex(sess)
    talk(sess, x)
    until_the_battle(sess)
    return sess, Fight(sess)


def win_until_the_end(sess, f, actors):
    """Attacking until the end screen, **without closing it**."""
    f.wait("COMMAND")
    for _ in range(30):
        if f.mode() == "END":
            return f
        alive = sum(1 for k in range(actors) if f.combatant_hp(k) > 0)
        f.turn(alive)
    raise AssertionError("the battle did not end")


def skills_between(actor, before, after):
    """The skills its table teaches on the levels it went through."""
    table = rules.section("actors")[actor]["skills"]
    return [s["skill_id"] for level in range(before + 1, after + 1)
            for s in table if s["level"] == level]


def level_page(actor, before, after):
    return level_lines(actor, after, skills_between(actor, before, after))


def test_the_victory_tells_the_experience_and_closes(core):
    """The Sentry's 20: nobody levels up, so a single page —the victory
    and the experience— and the A that follows closes the battle."""
    sess = boot(core)
    fight(sess, SENTRY_X)
    f = Fight(sess)
    earned = experience.troop_exp(SENTRY_TROOP)
    for actor in (KAEL, MIRA, TOBB):
        a = experience.actor(actor)
        level = experience.initial_level(a)
        assert experience.add_exp(a, level, experience.initial_exp(a),
                                  earned)[0] == level
    win_until_the_end(sess, f, 3)
    seen = pages(sess, f)
    assert len(seen) == 1, "one page, and the A after it closes: %r" % seen
    says_pages(seen, [victory_lines(earned, rules.troop_gold(SENTRY_TROOP))])


def test_the_one_that_levels_up_has_its_page_and_the_other_does_not(core):
    """The Assessor's: the pages are the victory's, Mira's and Tobb's, in
    the party's order, and **none of Kael's**."""
    earned = experience.troop_exp(GEM)
    sess, f = at_the_annex(core, ASSESSOR)
    from battle import exp_and_level
    before = {a: exp_and_level(sess, a) for a in (KAEL, MIRA, TOBB)}
    after = {a: experience.add_exp(experience.actor(a), before[a][1],
                                   before[a][0], earned)[0]
             for a in before}
    assert after[KAEL] == before[KAEL][1], "the case wants Kael to stay"
    assert after[MIRA] == before[MIRA][1] + 1
    assert after[TOBB] == before[TOBB][1] + 3
    assert not skills_between(MIRA, before[MIRA][1], after[MIRA])
    win_until_the_end(sess, f, 3)
    assert all(f.combatant_hp(k) > 0 for k in range(3)), \
        "the case wants all three standing"
    says_pages(pages(sess, f), [
        victory_lines(earned),
        level_page(MIRA, before[MIRA][1], after[MIRA]),
        level_page(TOBB, before[TOBB][1], after[TOBB]),
    ])


def test_the_skills_that_do_not_fit_go_on_in_another_page(core):
    """The Mentor's: Tobb up six, six skills, and the window has four lines.
    The first page carries the level and three; the second the other three,
    without repeating the level."""
    earned = experience.troop_exp(HOARD)
    sess, f = at_the_annex(core, MENTOR)
    from battle import exp_and_level
    exp, level = exp_and_level(sess, TOBB)
    after = experience.add_exp(experience.actor(TOBB), level, exp, earned)[0]
    expected = level_page(TOBB, level, after)
    assert len(expected) == 7, "the case wants six skills: %r" % expected
    win_until_the_end(sess, f, 1)
    seen = pages(sess, f)
    says_pages(seen, [victory_lines(earned), expected])
    assert len(seen) == 3, "the level and six skills over two pages: %r" % seen
    assert expected[0].split()[0] not in " ".join(seen[2]), seen


# --- the gold and the items ----------------------------------------------------------

def test_the_marauders_are_what_they_say():
    members = rules.section("troops")[MARAUDERS]["members"]
    assert len(members) == 3
    e = rules.section("enemies")[members[0]["enemy_id"]]
    assert (e["max_hp"], e["gold"], e["drop_id"], e["drop_prob"]) == (
        1, 95, DRAUGHT, 35)
    assert rules.troop_gold(MARAUDERS) == 285


def half_the_loot(sess, f):
    """Seed after seed until the team wins whole and the loot is neither
    none nor all: `BA_DROP_N`."""
    def play():
        check_turns(f.play_out(10))
        return (f.byte("BA_RESULT"), [f.combatant_hp(k) for k in range(3)],
                f.byte("BA_DROP_N"))

    def happened(result):
        outcome, hp, drops = result
        return outcome == engine.VICTORY and all(hp) and 0 < drops < 3
    (_, _, drops), _seed = until_it_happens(sess, play, happened)
    return drops


def gold(sess):
    raw = sess.console.ram(sess._ram("gold"), 3)
    return raw[0] | raw[1] << 8 | raw[2] << 16


def test_the_victory_gives_the_gold_and_items_and_tells_them(core):
    """The three's gold —their sum, exact— goes to the party, each item that
    came out adds one, and the message tells them, four lines a page. How
    many came out is the ROM's roll: `BA_DROP_N`, the inventory and the
    lines have to agree."""
    sess, f = at_the_annex(core, LOOTER)
    f.wait("COMMAND")
    gold_before, items_before = gold(sess), item(sess, DRAUGHT)
    drops = half_the_loot(sess, f)
    assert f.mode() == "END"
    assert gold(sess) == gold_before + rules.troop_gold(MARAUDERS)
    assert item(sess, DRAUGHT) == items_before + drops
    says_pages(pages(sess, f), [victory_lines(
        experience.troop_exp(MARAUDERS), rules.troop_gold(MARAUDERS),
        [DRAUGHT] * drops)], whole=False)


def test_the_item_that_comes_out_does_not_pass_the_cap(core):
    """`Game_Party::AddItem` caps at 99: with 99 carried the item is told
    all the same, and the inventory stays at 99."""
    sess, f = at_the_annex(core, HOARDER)
    f.wait("COMMAND")
    assert item(sess, DRAUGHT) == sess.symbol("ITEM_MAX")
    drops = half_the_loot(sess, f)
    assert drops
    assert item(sess, DRAUGHT) == sess.symbol("ITEM_MAX")


# --- past sixteen bits ------------------------------------------------------------

BOUNTY = 27


def test_a_bounty_past_sixteen_bits_is_given_and_told_whole(core):
    """The case `big-bounty`, Kael alone against the Bounty: an Ingot of 1
    HP that gives 300,000 experience and 125,000 gold, and a Colossus
    hidden all along, with 250,000 and 70,000 that it does not give
    —`GetExp` and `GetMoney` add up the dead—. The troop's sums need 24
    bits, and taking the hidden one's out borrows across the word. Kael's
    experience is RM2k's `ChangeExp` with all of it, capped as it caps; the
    gold all goes in, and the first page tells both numbers whole. Until
    2026-12-15 the converter refused a troop past 65,535."""
    ingot, colossus = rules.troop_enemies(BOUNTY)
    members = rules.section("troops")[BOUNTY]["members"]
    assert [m.get("invisible", False) for m in members] == [False, True]
    earned, money = ingot.exp, ingot.gold
    assert earned > 0xFFFF and money > 0xFFFF
    assert (earned + colossus.exp) & 0xFFFF < colossus.exp & 0xFFFF, \
        "the case wants the hidden one's low word to borrow"
    sess = playing(core, "big-bounty")
    until_the_battle(sess)
    f = Fight(sess)
    f.wait("COMMAND")
    hidden = sess.symbol("BA_PARTY_MAX") + 1
    assert f.word(f.s["BA_ONE"] + hidden * f.s["BA_BYTES"]
                  + f.s["BA_HPMAX"]) == 0xFFFF, \
        "the Colossus' 99,999 HP, cut to a word"
    from battle import exp_and_level
    exp, level = exp_and_level(sess, KAEL)
    gold_before = gold(sess)
    after = experience.add_exp(experience.actor(KAEL), level, exp, earned)
    win_until_the_end(sess, f, 1)
    seen = pages(sess, f)
    says_pages(seen[:1], [victory_lines(earned, money)], whole=False)
    assert exp_and_level(sess, KAEL) == (after[1], after[0])
    assert gold(sess) == min(gold_before + money, 999_999)


def test_the_colossus_hp_are_cut_and_the_build_says_it():
    """An enemy's HP are a word on the console: the Colossus' 99,999 come in
    as 65,535, and `degradations.json` says so, naming it —and its
    experience and gold, which fit, not—."""
    import json
    import os
    from rm2k_snes_harness import cartridge
    colossus = rules.troop_enemies(BOUNTY)[1]
    assert colossus.hp_max == 99_999
    with open(os.path.join(cartridge().directory, "degradations.json")) as file:
        lost = [loss["text"] for loss in json.load(file)["losses"]
                if loss["kind"] == "numbers-cut"]
    assert lost == ['enemy %d "Colossus" cut to what the console keeps: '
                    'HP 99999 to 65535' % colossus.number], lost
