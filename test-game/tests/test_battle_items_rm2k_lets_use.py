"""The battle's items that heal nothing or turn a switch on: the belfry, map
631, where Kael, Mira, fallen, and Tobb meet a Sentry with one of each.

RM2k's rule is easyrpg's `Game_Party::IsItemUsable`: any medicine not marked
"only outside battle", whatever it does, and a switch item with
`occasion_battle`, for who its `actor_set` lets. Seen in RPG_RT under Wine:

* a medicine that heals nothing is chosen, and spent, and its line has no
  result; one for the whole party does not ask for whom, and says one line;
* one that only removes death leaves who it raises at 1 HP;
* a switch item asks for nobody. Its switch is on when its turn comes, and the
  troop's page that waits for it runs before the next action, in the same turn.

Until 2026-12-19 they were all grey here, and A did nothing. In snes9x and in
bsnes.
"""

import pytest

from battle import Fight, held, item, message_on_screen, until_the_battle
from play import boot, go_to
from test_battle_special_items import open_the_items
import rules

KAEL, MIRA, TOBB = 7, 8, 9
WAY_HOME = 3
BISCUIT, GONG, WHISTLE, SALTS, CRUMBS = 334, 335, 336, 337, 338
STRUCK, BLOWN = 2904, 2905
NO_PAGE = 0xFFFF


def at_the_belfry(core):
    sess = boot(core)
    go_to(sess, "Belfry")
    until_the_battle(sess)
    f = Fight(sess)
    f.wait("COMMAND")
    return sess, f


def line(actor, number):
    return "%s %s" % (rules.actor(actor).name,
                      rules.section("items")[number]["name"])


def the_turn(sess, f, limit=900):
    """What the turn says, in order: each action's message, its rows in one,
    and each page's. With Mira's HP while each is up."""
    said, shown = [], NO_PAGE
    for _ in range(limit):
        mode = f.mode()
        if mode in ("COMMAND", "END"):
            return said
        page = f.word(sess.symbol("BA_PAGE_MSG")) if mode == "PAGE" else NO_PAGE
        if mode == "MESSAGE":
            sess.console.run(2)
            said.append((" ".join(" ".join(f.message_rows()).split()),
                         f.combatant_hp(1)))
        elif page != NO_PAGE and page != shown:
            said.append((" ".join(message_on_screen(sess, f)), f.combatant_hp(1)))
        shown = page
        f.play_frames()
    raise AssertionError("the turn did not end")


def test_the_list_offers_them_to_who_can_use_them(core):
    """Only the whistle's `actor_set` leaves Kael out; Way Home, which the team
    brings, is a switch item for the map."""
    sess, f = at_the_belfry(core)
    open_the_items(f)
    assert f.items_listed() == [
        (WAY_HOME, True), (BISCUIT, False), (GONG, False), (WHISTLE, True),
        (SALTS, False), (CRUMBS, False)]
    for _ in range(f.item_place(WHISTLE)):
        f.play_frames("right")
    f.play_frames()
    assert (f.mode(), f.byte("BA_ACTOR")) == ("ITEM", 0), "it was grey"
    f.play_frames("b")
    f.give_command(("defend",))
    open_the_items(f)
    assert f.items_usable() == [BISCUIT, GONG, WHISTLE, SALTS, CRUMBS]


@pytest.mark.parametrize("number, command", [
    (BISCUIT, ("item", held(BISCUIT), 0)),
    (CRUMBS, ("item", held(CRUMBS))),
], ids=["on-one", "on-everyone"])
def test_a_medicine_that_heals_nothing_is_spent(core, number, command):
    sess, f = at_the_belfry(core)
    f.give_command(command)
    assert f.byte("BA_ACTOR") == 2, "on to Tobb"
    f.give_command(("defend",))
    said = [text for text, _ in the_turn(sess, f)]
    used = [text for text in said if text.startswith(line(KAEL, number))]
    assert len(used) == 1, said
    assert used[0] == " ".join(
        (line(KAEL, number) + rules.terms()["use_item"]).split())
    assert item(sess, number) == 0


def test_one_that_only_removes_death_raises_with_1_hp(core):
    sess, f = at_the_belfry(core)
    # On Mira, below Kael, whom it can also go on.
    f.give_command(("item", held(SALTS), 1))
    f.give_command(("defend",))
    said = the_turn(sess, f)
    hp = [hp for text, hp in said if text.startswith(line(KAEL, SALTS))]
    assert hp == [1], said
    assert item(sess, SALTS) == 0


def test_a_switch_item_turns_it_on_and_the_troop_answers_that_turn(core):
    sess, f = at_the_belfry(core)
    answers = {k: page["event_commands"][0]["string"]
               for k, page in zip((STRUCK, BLOWN),
                                  rules.section("troops")[63]["pages"])}
    f.give_command(("item", held(GONG)))
    assert f.byte("BA_ACTOR") == 2, "on to Tobb"
    assert not sess.switch(STRUCK), "not on choosing it"
    f.give_command(("item", held(WHISTLE)))
    for turn in range(2):
        said = [text for text, _ in the_turn(sess, f)]
        for who, number, switch in ((KAEL, GONG, STRUCK), (TOBB, WHISTLE, BLOWN)):
            at = [n for n, text in enumerate(said)
                  if text.startswith(line(who, number))]
            if turn and number == GONG:
                assert not at, "Kael only defended"
                continue
            assert len(at) == 1, said
            assert said[at[0] + 1] == answers[switch], (
                "the page waits for the next action: %r" % said)
        assert (item(sess, GONG), item(sess, WHISTLE)) == (0, 1)
        if not turn:
            # The whistle does not wear out: again.
            f.give_command(("defend",))
            f.give_command(("item", held(WHISTLE)))
