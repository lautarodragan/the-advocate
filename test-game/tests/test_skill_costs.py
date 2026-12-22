"""A skill that costs 100 SP or more is in the lists, with its three digits.

How many places a cost takes is one number for the whole cartridge, read
from the skills its party can come to have —`cost_digits` in
`rm2k-snes-battle`—: two, or three when one of them costs 100 or more, as
one does here. The battle's list, the skills screen's and the actor choice
take their columns from it. Until 2026-12-22 the lists wrote two and the
converter left such a skill out of the cartridge: Vampires Dawn's Apocalypse
and Vampire Healing.

The arena's Herald teaches Mira Breath of Spring, a heal of 100, which she
has the SP for once, and calls the Sentry. The name is a long one, and the
goldens show it beside its cost.
"""

from rm2k_snes_harness import golden

from battle import Fight, fight, hp, sp
from play import TITLE_HEADROOM, boot, cursor_to, open_the_pause_menu
import rules
from screens import compare, press

HERALD = 29
KAEL, MIRA = 7, 8
BREATH_OF_SPRING = 74
SKILL = 1


def herald(core):
    sess = boot(core)
    fight(sess, HERALD)
    f = Fight(sess)
    f.wait("COMMAND")
    return sess, f


def test_the_database_is_what_it_says(core):
    cost = rules.section("skills")[BREATH_OF_SPRING]["sp_cost"]
    assert cost == 100
    sess, f = herald(core)
    assert cost <= f.combatant_sp(1) < 2 * cost
    for list_digits in ("BA_SKILL_COST_DIGITS", "SK_COST_DIGITS",
                        "TARGET_COST_DIGITS"):
        assert sess.symbol(list_digits) == len(str(cost))


def test_the_battle_offers_it_and_charges_it(core):
    """White next to Mend while Mira has the 100 for it; cast, they are
    gone."""
    sess, f = herald(core)
    before = f.combatant_sp(1)
    f.give_command(("defend",))
    names = f.open_skill_list()
    name = rules.section("skills")[BREATH_OF_SPRING]["name"]
    assert [c for n, c in names.items() if n and name.startswith(n)] \
        == [sess.symbol("ITEM_WHITE")]
    f.play_frames("right")
    golden("battle-skill-costs-100", sess.image(), core)
    f.play_frames("b", 10)
    f.give_command(("skill", 1, 0))
    f.give_command(("defend",))
    f.run_turn()
    assert f.combatant_sp(1) == before - 100


def test_the_menu_lists_it_and_casts_it(core):
    """After the battle, on the skills screen and on the actor choice, with
    its 100 on the line on top; and cast on Kael, who came out hurt."""
    sess, f = herald(core)
    f.play_out()
    f.close()
    assert hp(sess, KAEL) < rules.actor(KAEL).hp_max, "nobody hurt Kael"
    had = sp(sess, MIRA)
    open_the_pause_menu(sess)
    cursor_to(sess, SKILL, "pause menu")
    press(sess, "a", TITLE_HEADROOM)
    press(sess, "down")
    press(sess, "a", TITLE_HEADROOM)
    press(sess, "right")
    compare(sess, "skills-costs-100", core, "Mira's list")
    press(sess, "a", TITLE_HEADROOM)
    compare(sess, "heal-skill-costs-100", core, "the actor choice")
    before = hp(sess, KAEL)
    press(sess, "a", 20)
    assert hp(sess, KAEL) > before
    assert sp(sess, MIRA) == had - 100
    press(sess, "b", TITLE_HEADROOM)
    compare(sess, "skills-costs-100-spent", core, "her list without the SP")
