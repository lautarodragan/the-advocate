"""The battle's lists open at the last one A was pressed on.

Asked of RPG_RT 2000 under Wine on 2026-12-24, on this same dojo, map 631:

* The items' place is the party's: Kael presses A on the Gong, and the list
  of whoever is next opens on it, that turn and the ones after.
* The skills' is each actor's: Mira's list opens at its first after Kael took
  his second, and Kael's opens on his second the turn after.
* It is the A that counts, on a grey one too, and before any target is
  chosen. Moving the cursor and leaving with B does not.
* A list that got shorter opens on its last one.
* The next battle starts at the first again.

Until that day both opened at the first every time. The battles are the
dojo's, with Kael, Mira, fallen, and Tobb, who carry one of each item, and
those of the case `battles-counted`; `BA_ITEM_SEL` and `BA_SKILL_SEL` are the cursors the screen draws.
"""

from battle import Fight, item, until_the_battle
from play import playing
from test_battle_items_rm2k_lets_use import GONG, WHISTLE, at_the_dojo
from test_battle_special_items import open_the_items
from test_battles_counted import flee

KAEL, TOBB = 0, 2


def opens_at(f, which):
    """Where the list opens, from the commands, and its list left open."""
    open_the_items(f) if which == "ITEM" else f.open_skill_list()
    return f.byte("BA_%s_SEL" % which)


def test_the_items_place_is_the_party_s(core):
    sess, f = at_the_dojo(core)
    assert opens_at(f, "ITEM") == 0
    # Moved and left with B: it does not count.
    f.mark("ITEM", 4)
    f.play_frames("b")
    assert opens_at(f, "ITEM") == 0, "leaving with B kept the cursor"
    # A on a grey one does, though nothing is chosen.
    whistle = f.item_place(WHISTLE)
    f.mark("ITEM", whistle)
    f.play_frames()
    assert (f.mode(), f.byte("BA_ACTOR")) == ("ITEM", KAEL)
    f.play_frames("b")
    assert opens_at(f, "ITEM") == whistle
    # And the Gong, which passes on to Tobb.
    gong = f.item_place(GONG)
    f.mark("ITEM", gong)
    f.play_frames()
    assert f.byte("BA_ACTOR") == TOBB
    assert opens_at(f, "ITEM") == gong, "Tobb's list is not where Kael left it"
    f.play_frames("b")
    f.give_command(("defend",))
    f.run_turn()
    assert opens_at(f, "ITEM") == gong, "the turn after"


def test_a_shorter_list_opens_on_its_last_one(core):
    sess, f = at_the_dojo(core)
    open_the_items(f)
    listed = len(f.items_listed())
    # The Crumbs, for everyone and the last of the list: spent on choosing.
    f.mark("ITEM", listed - 1)
    crumbs = f.items_listed()[-1][0]
    f.play_frames()
    assert item(sess, crumbs) == 0 and f.byte("BA_ACTOR") == TOBB
    assert opens_at(f, "ITEM") == listed - 2


def test_the_skills_place_is_each_actor_s(core):
    sess, f = at_the_dojo(core)
    assert opens_at(f, "SKILL") == 0
    f.mark("SKILL", 1)
    f.play_frames()
    f.wait("TARGET")
    # Before any target: back from it, and back in.
    f.play_frames("b")
    f.play_frames("b")
    assert opens_at(f, "SKILL") == 1
    f.play_frames()
    f.wait("TARGET")
    f.play_frames()
    assert f.byte("BA_ACTOR") == TOBB
    assert opens_at(f, "SKILL") == 0, "Tobb's list opened where Kael's was"
    f.play_frames("b")
    f.give_command(("defend",))
    f.run_turn()
    assert f.byte("BA_ACTOR") == KAEL
    assert opens_at(f, "SKILL") == 1, "the turn after"


def test_the_next_battle_starts_at_the_first(core):
    sess = playing(core, "battles-counted")
    until_the_battle(sess)
    f = Fight(sess)
    f.wait("COMMAND")
    f.open_skill_list()
    f.mark("SKILL", 1)
    f.play_frames()
    f.wait("TARGET")
    f.play_frames("b")
    f.play_frames("b")
    assert opens_at(f, "SKILL") == 1
    f.play_frames("b")
    for _ in range(5):
        f.play_frames("up")
    flee(f)
    f.close()
    until_the_battle(sess)
    f = Fight(sess)
    f.wait("COMMAND")
    assert opens_at(f, "SKILL") == 0, "the last battle's place outlived it"
