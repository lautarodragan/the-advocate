"""The enemies' conditions in battle, put by `ChangeMonsterCondition`.

Two of the annex's fighters, each a troop page that puts a condition:

* **Charm** (state 5), the Tamer's Scrap, troop 18: "is being
  controlled!", restriction 3 —it attacks those on its side—, four turns
  and then it goes on its own, and a hit removes it. The page runs at the
  start and puts it on the Scrapper, which from the first turn hits one of
  its side —the Wasp or itself— until it breaks free;
* **Barbs** (state 4), the Carver's Grove, troop 16: attack, defense and
  agility halved, accuracy at 75 %, two turns and then half of the time it
  goes away.

The team always defends, so nobody hits the enemy and the condition lasts
what the database says. **What is checked is what RM2k's rules fix**: the
condition the page puts, the parameters it halves —exact—, that it lasts at
least its `hold_turn`, that Charm makes every hit of the Scrapper's land on
its own side and that it is gone by the turn its 100 % release comes, every
message with the database's exact text and the recovery one on the turn
it goes, and every attack keeping the books (`battle.Turn`). **What rolls
is not predicted**: on which turn the Barbs' 50 % release lands, whom the
Scrapper picks.

It was A Blurred Line's `test_battle_conditions_golden.py`, with Control
and BarkWall on its droid and Giant and test pages, until 2026-11-30.
"""

from rm2k_snes_harness import engine, golden

from battle import (Fight, Symbols, Turn, lines, talk, to_the_annex,
                    until_the_battle)
from play import boot
import rules

CARVER, TAMER = 26, 30
GROVE, SCRAP = 16, 18
S_CARVE, S_TAME = 1365, 1367
BARBS, CHARM = 4, 5


def condition(number):
    return rules.section("states")[number]


def page_conditions(troop, switch):
    """`[place, removes, condition]` of each `ChangeMonsterCondition` of the
    switch's page."""
    pages = [p for p in rules.section("troops")[troop]["pages"]
             if p["condition"]["flags"].get("switch_a")
             and p["condition"]["switch_a_id"] == switch]
    assert len(pages) == 1, pages
    return [c["parameters"][:3] for c in pages[0]["event_commands"]
            if c["code"] == 13130]


def test_the_conditions_are_what_they_say():
    assert page_conditions(SCRAP, S_TAME) == [[0, 0, CHARM]]
    assert page_conditions(GROVE, S_CARVE) == [[0, 0, BARBS]]
    charm = condition(CHARM)
    assert (charm["restriction"], charm["hold_turn"],
            charm["auto_release_prob"], charm["release_by_damage"]) \
        in ((3, 4, 100, 100), ("attack_ally", 4, 100, 100))
    assert charm["message_recovery"]
    barbs = condition(BARBS)
    assert (barbs["hold_turn"], barbs["auto_release_prob"],
            barbs["reduce_hit_ratio"]) == (2, 50, 75)
    assert (barbs["affect_attack"], barbs["affect_defense"],
            barbs["affect_spirit"], barbs["affect_agility"]) \
        == (True, True, False, True)
    assert barbs["message_recovery"]


# --- the console's battle ----------------------------------------------------------

def at(core, x):
    sess = boot(core)
    to_the_annex(sess)
    talk(sess, x)
    until_the_battle(sess)
    return sess, Fight(sess)


def rom_conditions(sess, k):
    """`[[condition, turns], ...]` of combatant `k`, from `ba_states`."""
    places = sess.symbol("ST_PLACES")
    raw = sess.console.ram(sess._ram("ba_states") + k * 2 * places,
                           2 * places)
    return [[raw[2 * i], raw[2 * i + 1]] for i in range(places)
            if raw[2 * i]]


def has(sess, k, number):
    return any(c == number for c, _ in rom_conditions(sess, k))


def rom_parameters(sess, k):
    s = Symbols(sess)
    d = s["BA_ONE"] + k * s["BA_BYTES"]

    def word(field):
        return int.from_bytes(sess.console.ram(d + s[field], 2), "little")
    return [word("BA_ATK"), word("BA_DEF"), word("BA_SPI"), word("BA_AGI")]


def battle_message(sess):
    return [r.strip() for r in lines(sess, engine.BA_MSG_ROW1, 4)
            if r.strip()]


def play_turn(sess, f, golden_of=None, core=None, limit=4000):
    """The team defends and the turn is passed pressing A: the condition
    messages that came out, each with its rows, and the turn's attacks as a
    `battle.Turn`. With `golden_of` —`{text: name}`— the golden of the first
    message that says that text."""
    before = f.hps()
    for _ in range(3):
        if f.mode() != "COMMAND":
            break
        f.give_command(("defend",))
    s = Symbols(sess)
    seen, acts = [], []
    previous = None
    read, frames = False, 0
    for n in range(limit):
        if f.mode() in ("COMMAND", "END"):
            return seen, Turn(acts, before)
        message = f.mode() == "MESSAGE"
        of_condition = message and f.byte("BA_MTYPE") == s["BA_MSG_STATE"]
        wait = f.byte("BA_WAIT")
        new = message and (previous is None or wait > previous)
        if new and f.byte("BA_MTYPE") == s["BA_MSG_ATTACK"]:
            acts.append(f.act(acts[-1].hp if acts else before))
        if of_condition and new:
            read, frames = False, 0
        previous = wait if message else None
        press = n % 6 < 2
        if of_condition and not read:
            press = False
            frames += 1
            if frames == 12:
                read = True
                says = battle_message(sess)
                seen.append(says)
                for text, name in list((golden_of or {}).items()):
                    if text in " ".join(says):
                        golden(name, sess.image(), core)
                        golden_of.pop(text)
        sess.console.hold(*(("a",) if press else ()))
        sess.console.run(1)
    raise AssertionError("the turn did not end")


def play_until_it_goes(sess, f, number, k, golden_of, core, turns=12):
    out = []
    for _ in range(turns):
        if f.mode() != "COMMAND":
            break
        had = has(sess, k, number)
        seen, turn = play_turn(sess, f, golden_of, core)
        out.append((had, [" ".join(m) for m in seen], turn.check()))
        if not has(sess, k, number):
            break
    return out


def says_the_databases(played, name, number):
    c = condition(number)
    texts = {name + c["message_recovery"], name + c["message_affected"]}
    for t, (_, seen, _) in enumerate(played):
        for m in seen:
            assert m in texts, "turn %d said %r" % (t + 1, m)
        gone = t == len(played) - 1
        assert (name + c["message_recovery"] in seen) == gone, (
            "turn %d: the recovery message and the condition disagree"
            % (t + 1))


def test_the_charmed_scrapper_hits_its_own_until_it_breaks_free(core):
    """The Scrapper, charmed from turn 0, hits one of its side every turn it
    holds it until it breaks free: by a hit, or after its `hold_turn` of 4,
    when the 100 % release comes. The case demands a hit on its own side and
    the release with its message, and its golden."""
    sess, f = at(core, TAMER)
    f.wait("COMMAND")
    g = sess.symbol("BA_PARTY_MAX")
    assert [c for c, _ in rom_conditions(sess, g)] == [CHARM], \
        "the page had to charm the Scrapper at the start"
    goldens = {condition(CHARM)["message_recovery"]: "battle-charm-frees"}
    played = play_until_it_goes(sess, f, CHARM, g, goldens, core)
    scrapper = rules.troop_enemies(SCRAP)[0].name
    says_the_databases(played, scrapper, CHARM)
    hits = [a for had, _, turn in played if had for a in turn.attacks()
            if a.who == g]
    assert hits and all(a.target >= g for a in hits), (
        "the charmed Scrapper had to hit its own: %r" % hits)
    assert not has(sess, g, CHARM)
    assert sum(had for had, _, _ in played) <= \
        condition(CHARM)["hold_turn"] + 1
    assert not goldens, "the message %r did not come out" % list(goldens)


def test_the_barbs_lower_the_ogres_parameters(core):
    """The Carver's page puts the Barbs on the Ogre at the start: attack,
    defense and agility halved, spirit untouched. Two turns for sure, then
    half of the time it goes, with its message —the golden— and the
    parameters back."""
    sess, f = at(core, CARVER)
    for n in range(3000):
        if f.mode() == "COMMAND":
            break
        sess.console.hold(*(("a",) if n % 6 < 2 else ()))
        sess.console.run(1)
    assert f.mode() == "COMMAND"
    g = sess.symbol("BA_PARTY_MAX")
    ogre = rules.troop_enemies(GROVE)[0]
    whole = [ogre.attack, ogre.defense, ogre.spirit, ogre.agility]
    assert [c for c, _ in rom_conditions(sess, g)] == [BARBS]
    assert rom_parameters(sess, g) == [ogre.attack // 2, ogre.defense // 2,
                                       ogre.spirit, ogre.agility // 2]
    goldens = {condition(BARBS)["message_recovery"]: "battle-barbs-gone"}
    played = play_until_it_goes(sess, f, BARBS, g, goldens, core)
    says_the_databases(played, ogre.name, BARBS)
    assert sum(had for had, _, _ in played) >= 3, \
        "the Barbs went away before their `hold_turn`"
    assert not has(sess, g, BARBS)
    assert rom_parameters(sess, g) == whole, "the parameters did not come back"
    assert not goldens, "the message %r did not come out" % list(goldens)
