"""A medicine, or a skill on its own side, removes the conditions it lists.

The party holds conditions on the map, and RM2k's way out of a Poison is a
medicine whose `state_set` lists it. What RM2k does is easyrpg's
`Game_Battler::UseItem` from the menu —each condition of `state_set` the
actor holds goes, `was_used |= HasState`, and the item is spent only if it
was of use— and `Game_Battler::UseSkill` for a skill on its own side, whose
SP are spent the same way; in battle, the list offers a medicine that only
removes conditions —`Game_Party::IsItemUsable`— and `Item::vExecute`
removes them, each with its `message_recovery` after the HP and SP lines.

The cases, from the tester's "Battle": the party is Kael and Mira, Kael
poisoned, with two Antidotes (22) and a Remedy (23), which cures Poison and
Blind (7), and no Way Home, so the items screen starts with the Antidote.
`medicine-conditions` teaches Mira Cure (4), which cures Poison;
`medicine-battle` blinds Mira too and fights the Wasps.

It came from A Blurred Line's suite, in the ports, on 2026-11-30, where
the party was Kersh and Talan and the items its Antidote and OmniAntidote.
"""

import rules
from battle import Fight, in_the_wram, item, sp, until_the_battle
from play import TITLE_HEADROOM, playing, screen_opened, tap

KAEL, MIRA = 7, 8
ANTIDOTE, REMEDY, CURE = 22, 23, 4
POISON, BLIND = 2, 7
SETTLE = 60


def ids(flags):
    return [i + 1 for i, on in enumerate(flags) if on]


def test_the_database_has_what_the_cases_assume():
    items = rules.section("items")
    for number in (ANTIDOTE, REMEDY):
        medicine = items[number]
        assert medicine["type"] in (6, "medicine")
        assert not medicine.get("ko_only")
        assert not any(medicine.get(k) for k in (
            "recover_hp", "recover_hp_rate", "recover_sp", "recover_sp_rate")), \
            "it only removes conditions"
    assert ids(items[ANTIDOTE]["state_set"]) == [POISON]
    assert ids(items[REMEDY]["state_set"]) == [POISON, BLIND]
    cure = rules.section("skills")[CURE]
    assert ids(cure["state_effects"]) == [POISON]
    assert cure["scope"] in (3, "ally")
    assert rules.items_usable_in_battle([ANTIDOTE, REMEDY]) == [ANTIDOTE, REMEDY]


def places(sess, actor):
    raw = sess.console.ram(sess.symbol("FAR_ACT_STATES") + 8 * actor, 8)
    return [raw[i] for i in range(0, 8, 2) if raw[i]]


def battle_places(sess, k):
    raw = sess.console.ram(in_the_wram(sess.symbol("ba_states")) + 8 * k, 8)
    return [raw[i] for i in range(0, 8, 2) if raw[i]]


def press(sess, button, frames=SETTLE):
    tap(sess, button)
    sess.console.run(frames)


def in_the_case(core):
    sess = playing(core, "medicine-conditions")
    sess.until("the page over", lambda: sess.switch(1401), 600)
    sess.until_control()
    assert places(sess, KAEL) == [POISON]
    assert places(sess, MIRA) == []
    assert (item(sess, ANTIDOTE), item(sess, REMEDY)) == (2, 1)
    for _ in range(6):
        tap(sess, "b")
        if screen_opened(sess):
            break
    sess.screen_up()
    return sess


def use_the_antidote(sess, actor_row):
    """Item, the Antidote —the first: the party carries nothing before
    it— and A on row `actor_row` of the party."""
    press(sess, "a", TITLE_HEADROOM)          # Item
    press(sess, "a", TITLE_HEADROOM)          # the Antidote: the choice
    for _ in range(actor_row):
        press(sess, "down", 10)
    press(sess, "a", 20)


def test_an_antidote_from_the_menu_cures_the_poison_and_is_spent(core):
    sess = in_the_case(core)
    use_the_antidote(sess, 0)
    assert places(sess, KAEL) == [], (
        "Kael still holds %r after the Antidote" % places(sess, KAEL))
    assert item(sess, ANTIDOTE) == 1, (
        "%d Antidotes are left after using one of two" % item(sess, ANTIDOTE))
    assert sess.byte("menu_open")


def test_an_antidote_on_one_not_poisoned_is_not_spent(core):
    """`was_used` false: on Mira, who holds nothing, RM2k does not spend
    it."""
    sess = in_the_case(core)
    use_the_antidote(sess, 1)
    assert item(sess, ANTIDOTE) == 2
    assert places(sess, KAEL) == [POISON], "it went to Kael"


def test_the_cure_skill_cures_from_the_menu_and_costs_its_sp(core):
    """Skill, Mira, Cure —the first of her list— on Kael: the Poison goes
    and Mira pays its SP, once. On Kael again, now with nothing to remove,
    it is of no use and costs nothing."""
    sess = in_the_case(core)
    cost = rules.section("skills")[CURE]["sp_cost"]
    before = sp(sess, MIRA)
    assert before >= cost, "Mira cannot pay for the Cure"
    press(sess, "down", 10)
    press(sess, "a", TITLE_HEADROOM)          # whose
    press(sess, "down", 10)
    press(sess, "a", TITLE_HEADROOM)          # Mira's list
    press(sess, "a", TITLE_HEADROOM)          # Cure: the choice
    assert sess.byte("menu_open")
    press(sess, "a", 20)                      # on Kael, the first row
    assert places(sess, KAEL) == [], (
        "Kael still holds %r after the skill" % places(sess, KAEL))
    assert sp(sess, MIRA) == before - cost
    press(sess, "a", 20)
    assert sp(sess, MIRA) == before - cost, "a cure with nothing to cure cost SP"


def through_the_turn(fight, limit=900):
    """Runs the turn, and returns every message it showed as `(type, who,
    whether it is a result of the queue, which)`."""
    sess = fight.sess
    res = lambda name: sess.console.ram(in_the_wram(sess.symbol(name)), 1)[0]
    seen = []
    for _ in range(limit):
        if fight.mode() in ("COMMAND", "END"):
            return seen
        if fight.mode() == "MESSAGE":
            shown = (fight.byte("BA_MTYPE"), fight.byte("BA_MWHO"),
                     res("ba_res_show"), res("ba_res_i"))
            if not seen or seen[-1] != shown:
                seen.append(shown)
        fight.play_frames()
    raise AssertionError("the turn did not end")


def test_in_battle_the_list_offers_them_and_they_cure(core):
    """Kael gives himself the Antidote and Mira herself the Remedy: both are
    in the list, each is spent on choosing it, Kael's Poison and Mira's
    Blind go, and each actor's item message is followed by a result of the
    queue, the condition's `message_recovery`."""
    sess = playing(core, "medicine-battle")
    until_the_battle(sess)
    fight = Fight(sess)
    fight.wait("COMMAND")
    assert battle_places(sess, 0) == [POISON]
    assert battle_places(sess, 1) == [BLIND]
    fight.give_command(("item", 0, 0))        # Kael: the Antidote, on himself
    assert item(sess, ANTIDOTE) == 1
    fight.give_command(("item", 1, 1))        # Mira: the Remedy, on herself
    assert item(sess, REMEDY) == 0
    shown = through_the_turn(fight)
    assert battle_places(sess, 0) == [], battle_places(sess, 0)
    assert battle_places(sess, 1) == [], battle_places(sess, 1)
    kind = sess.symbol("BA_MSG_ITEM")
    for who in (0, 1):
        mine = [m for m in shown if m[1] == who and m[0] == kind]
        assert [m[2] for m in mine] == [0, 1], (
            "actor %d's messages: %r" % (who, shown))
