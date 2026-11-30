"""The party's conditions on the map and across a won battle.

RM2k's actors hold conditions —`Game_Actor`'s `states`— outside battle
too. The case `party-conditions`, from the tester's "Battle", makes the
party Kael and Mira and walks the paths a page has to them, writing what
`IsActorConditioned` answered into variables 2300 to 2305, 1 for yes and 2
for no:

* `ChangeCondition` gives Poison (2) and Blind (7) to the party and takes
  Blind away from Kael: Kael has no Blind (2300), Mira has it (2301);
* a battle against the Wasps, which the party wins standing —Mira's HP
  after it in 2307—: Poison persists, `type` "persists", and Mira still has
  it (2302); Blind ends with the battle and `RemoveBattleStates` takes it
  (2303);
* a lethal `ChangeHP` fells Kael: his death's purge takes his Poison
  (2304);
* `FullHeal`: Mira has nothing (2305).

The console has to answer what RM2k does, and the places, read from RAM,
have to say the same.

It came from A Blurred Line's suite, in the ports, on 2026-11-30, where its
party was Kersh and Talan and the battle its troop 82. Blind is this
database's condition 7.
"""

import rules
from battle import Fight, until_the_battle
from play import playing

KAEL, MIRA = 7, 8
POISON, BLIND = 2, 7
YES, NO = 1, 2


def test_the_database_has_what_the_case_assumes():
    states = rules.section("states")
    poison, blind = states[POISON], states[BLIND]
    assert poison["type"] in (1, "persists") and not poison.get("auto_release_prob"), \
        "Poison should outlive the battle"
    assert blind["type"] in (0, "ends"), "Blind should end with the battle"
    # Death's priority is what purges the poison of the one who falls.
    assert states[1]["priority"] - 10 >= poison["priority"]


def places(sess, actor):
    raw = sess.console.ram(sess.symbol("FAR_ACT_STATES") + 8 * actor, 8)
    return [raw[i] for i in range(0, 8, 2) if raw[i]]


def won(sess, fight, limit=12):
    """Every enemy at 1 HP and the party at 999, so nobody in it falls —a
    fallen one's death would take its Poison—, and the party attacks until
    it wins. Poked: what is looked at is what the battle leaves, not how it
    is won."""
    s = fight.s
    for k in range(2):
        address = s["BA_ONE"] + k * s["BA_BYTES"]
        sess.console.write_ram(address, [0xE7, 0x03])
        sess.console.write_ram(address + s["BA_HPMAX"], [0xE7, 0x03])
    for k in range(s["BA_PARTY_MAX"], s["BA_COMB_MAX"]):
        address = s["BA_ONE"] + k * s["BA_BYTES"]
        if list(sess.console.ram(address, 2)) != [0, 0]:
            sess.console.write_ram(address, [1, 0])
    for _ in range(limit):
        for _ in range(600):
            if fight.mode() in ("COMMAND", "END"):
                break
            fight.play_frames()
        if fight.mode() == "END":
            return fight.close()
        fight.turn(2)
    raise AssertionError("the party did not win against the Wasps")


def test_conditions_on_the_map_and_across_a_battle(core):
    sess = playing(core, "party-conditions")
    until_the_battle(sess)
    fight = Fight(sess)
    assert places(sess, KAEL) == [POISON]
    assert places(sess, MIRA) == [POISON, BLIND]
    won(sess, fight)
    sess.until("the page over", lambda: sess.switch(1401), 600)
    seen = {n: sess.variable(n) for n in range(2300, 2306)}
    assert sess.variable(2307) > 0, "Mira fell in the battle"
    assert seen == {2300: NO, 2301: YES, 2302: YES, 2303: NO, 2304: NO,
                    2305: NO}, seen
    assert places(sess, MIRA) == []
    assert places(sess, KAEL) == []
