"""Items used from the pause menu at the camp: medicines, a special item
that casts a skill, an item of several uses, and a material.

What RM2k does is easyrpg's `Scene_ActorTarget::UpdateItem` and
`Game_Party::UseItem` on the chosen actor —through the item's `actor_set`
and `Game_Battler::UseItem`—: one is spent if it worked, and the choice
stays open with the panel up to date.

The party is the whole camp —Wren, Bartholomew, Ossie and Pim— and the
medicine chest's: two Hardtacks (30 HP; Bartholomew, a cook, will not eat
one), a Mulled Wine (20 SP), two Cloudy Draughts (a special item that casts
Cloudy Mend; Pim may not use them), an Ember Feather (gets the fallen up,
and is of no use to a standing one) and two Agility Pills (a material); the
barrel's Tonic has three sips. The fire-eater's small trick hurts everyone
and his big finish knocks Bartholomew out.

All in hardware frames: with the menu open `ticks` does not advance.

A Blurred Line's `test_menu_heal_drawing.py`, `test_menu_special_items.py`,
`test_item_uses.py` and `test_materials.py`, in the ports, until
2026-11-30, where the party, the HP and the inventory came from test pages
or were written in RAM, and the item of three uses was a copy of the ROM
with a byte changed.
"""

from battle import exp_and_level, hp, sp
from play import (BIG_FINISH, SMALL_TRICK, TITLE_HEADROOM, CAMP_LANDING,
                  forget_saves, load, open_the_pause_menu, save_at_the_camp,
                  step, the_whole_camp)
import pytest
from rm2k_snes_harness import core_name
import rules
from screens import compare, press, settle

WREN, BARTHOLOMEW, OSSIE, PIM = 11, 12, 15, 16
PARTY = (WREN, BARTHOLOMEW, OSSIE, PIM)
HARDTACK, WINE, DRAUGHT, FEATHER, PILL = 269, 270, 271, 272, 273
TONIC = 291
DRAUGHT_SKILL = 57


def count(sess, number):
    return sess.console.ram((sess.symbol("far_items") & 0x1FFFF) + number, 1)[0]


def carried(sess):
    return [n for n in range(1, 301) if count(sess, n)]


def fighter(sess, actor):
    return rules.actor(actor, level=exp_and_level(sess, actor)[1])


def choice_for(sess, item):
    """The items screen, and A on `item`: the actor choice."""
    open_the_pause_menu(sess)
    press(sess, "a", TITLE_HEADROOM)
    for _ in range(carried(sess).index(item)):
        press(sess, "down")
    press(sess, "a", TITLE_HEADROOM)
    assert sess.byte("menu_open")
    return sess


def use_on(sess, actor):
    """The bar from the first row to `actor`'s, and A."""
    for _ in range(PARTY.index(actor)):
        press(sess, "down")
    press(sess, "a", 20)


# --- medicines -----------------------------------------------------------------


def test_the_hardtack_heals_from_the_menu_and_is_used_up(core):
    """Wren, singed to 7: the Hardtack adds 30, one is spent, and the choice
    stays open with her new HP, as `Scene_ActorTarget`."""
    sess = choice_for(the_whole_camp(core, SMALL_TRICK), HARDTACK)
    assert hp(sess, WREN) == 7
    use_on(sess, WREN)
    assert hp(sess, WREN) == 37
    assert count(sess, HARDTACK) == 1
    assert sess.byte("menu_open")
    compare(sess, "heal-choice-healed", core, "the choice after the Hardtack")


def test_the_hardtack_caps_at_the_maximum(core):
    """Ossie, singed from his 80 to 23, and the Hardtack twice: 53, then
    the 80 of his maximum and not 83."""
    sess = choice_for(the_whole_camp(core, SMALL_TRICK), HARDTACK)
    cap = fighter(sess, OSSIE).hp_max
    use_on(sess, OSSIE)
    press(sess, "a", 20)
    assert hp(sess, OSSIE) == min(cap, cap - 57 + 60)


def test_the_hardtack_is_not_used_up_on_someone_full(core):
    sess = choice_for(the_whole_camp(core), HARDTACK)
    use_on(sess, WREN)
    assert count(sess, HARDTACK) == 2, "the Hardtack was spent on a whole Wren"


def test_the_hardtack_does_not_raise_the_fallen(core):
    sess = choice_for(the_whole_camp(core, BIG_FINISH), HARDTACK)
    use_on(sess, BARTHOLOMEW)
    assert hp(sess, BARTHOLOMEW) == 0
    assert count(sess, HARDTACK) == 2


def test_the_hardtack_is_no_use_to_who_cannot_use_it(core):
    """`Game_Actor::IsItemUsable`: the Hardtack's `actor_set` leaves out
    Bartholomew. Singed, A on him does nothing."""
    sess = choice_for(the_whole_camp(core, SMALL_TRICK), HARDTACK)
    before = hp(sess, BARTHOLOMEW)
    use_on(sess, BARTHOLOMEW)
    assert hp(sess, BARTHOLOMEW) == before
    assert count(sess, HARDTACK) == 2


def test_the_wine_restores_sp(core):
    """Ossie, worn out to 0 SP: the wine adds 20, capped at his 10."""
    sess = choice_for(the_whole_camp(core), WINE)
    assert sp(sess, OSSIE) == 0
    use_on(sess, OSSIE)
    assert sp(sess, OSSIE) == fighter(sess, OSSIE).sp_max == 10
    assert count(sess, WINE) == 0


def test_the_feather_revives_the_fallen(core):
    """The Ember Feather, `ko_only` and with death in its `state_set`, on
    Bartholomew knocked out: `max(1, 25 * max / 100)`."""
    sess = choice_for(the_whole_camp(core, BIG_FINISH), FEATHER)
    compare(sess, "choice-dead", core, "the choice with Bartholomew fallen")
    use_on(sess, BARTHOLOMEW)
    settle(sess)
    assert hp(sess, BARTHOLOMEW) == max(1, 25 * fighter(sess, BARTHOLOMEW).hp_max // 100)
    assert count(sess, FEATHER) == 0
    compare(sess, "choice-raised", core, "the choice after the feather")


def test_the_feather_is_no_use_on_one_standing(core):
    sess = choice_for(the_whole_camp(core, SMALL_TRICK), FEATHER)
    before = hp(sess, WREN)
    use_on(sess, WREN)
    assert hp(sess, WREN) == before
    assert count(sess, FEATHER) == 1


def test_the_last_feather_leaves_the_list_on_return(core):
    """`Scene_Item::Continue` rebuilds the list: the feather, spent, is no
    longer in it when B goes back."""
    sess = choice_for(the_whole_camp(core, BIG_FINISH), FEATHER)
    use_on(sess, BARTHOLOMEW)
    press(sess, "b", TITLE_HEADROOM)
    compare(sess, "items-after-the-feather", core, "the list without the feather")


# --- the special item -------------------------------------------------------------


def draught_range(sess, caster):
    who = fighter(sess, caster)
    return rules.skill_range(DRAUGHT_SKILL, who, who)


def test_a_draught_heals_with_the_highest_levels_spirit_and_is_spent(core):
    """Wren singed: Bartholomew, level 12, the highest who can act and may
    use it, casts it, so her HP are inside his range; one is spent and the
    choice stays, with the draught's name and one left."""
    sess = choice_for(the_whole_camp(core, SMALL_TRICK), DRAUGHT)
    compare(sess, "draught-choice", core, "the choice for the Cloudy Draught")
    before = hp(sess, WREN)
    sps = {a: sp(sess, a) for a in PARTY}
    use_on(sess, WREN)
    low, high = draught_range(sess, BARTHOLOMEW)
    top = fighter(sess, WREN).hp_max
    assert min(top, before + low) <= hp(sess, WREN) <= min(top, before + high)
    assert {a: sp(sess, a) for a in PARTY} == sps, "the draught spent SP"
    assert count(sess, DRAUGHT) == 1
    assert sess.byte("menu_open")


def test_with_the_highest_fallen_the_next_one_who_may_use_it_casts_it(core):
    """Bartholomew knocked out cannot act, and Pim, level 8, is left out by
    the draught's `actor_set`: Ossie, level 4, casts it on Wren, singed."""
    sess = the_whole_camp(core, SMALL_TRICK, BIG_FINISH)
    choice_for(sess, DRAUGHT)
    before = hp(sess, WREN)
    use_on(sess, WREN)
    low, high = draught_range(sess, OSSIE)
    top = fighter(sess, WREN).hp_max
    assert min(top, before + low) <= hp(sess, WREN) <= min(top, before + high)
    assert count(sess, DRAUGHT) == 1


def test_on_someone_full_the_draught_is_not_spent(core):
    sess = choice_for(the_whole_camp(core), DRAUGHT)
    use_on(sess, WREN)
    assert count(sess, DRAUGHT) == 2


def test_the_draught_does_not_raise_the_fallen(core):
    sess = choice_for(the_whole_camp(core, BIG_FINISH), DRAUGHT)
    use_on(sess, BARTHOLOMEW)
    assert hp(sess, BARTHOLOMEW) == 0
    assert count(sess, DRAUGHT) == 2


def test_the_items_screen_shows_the_draught_in_white(core):
    sess = the_whole_camp(core)
    open_the_pause_menu(sess)
    press(sess, "a", TITLE_HEADROOM)
    for _ in range(carried(sess).index(DRAUGHT)):
        press(sess, "down")
    compare(sess, "items-draught", core, "the cursor on the Cloudy Draught, white")


# --- several uses ---------------------------------------------------------------


def used(sess, item):
    return sess.console.ram((sess.symbol("FAR_ITEM_USAGE") & 0x1FFFF) + item, 1)[0]


def test_a_tonic_of_three_uses_is_spent_on_the_third(core):
    """Three sips on Ossie, singed twice down to 1, A after A in the
    choice: the Tonic stays with one and two uses counted, and the third
    spends it. Each sip heals its 20, which says the A was a use."""
    sess = choice_for(the_whole_camp(core, SMALL_TRICK, SMALL_TRICK), TONIC)
    assert hp(sess, OSSIE) == 1
    for _ in range(PARTY.index(OSSIE)):
        press(sess, "down")
    for n, (tonics, uses) in enumerate([(1, 1), (1, 2), (0, 0)], 1):
        before = hp(sess, OSSIE)
        press(sess, "a", 20)
        assert hp(sess, OSSIE) == before + 20, "sip %d did not heal 20" % n
        assert (count(sess, TONIC), used(sess, TONIC)) == (tonics, uses), (
            "after %d sips: %d tonics with %d uses counted, and RM2k leaves "
            "%d with %d" % (n, count(sess, TONIC), used(sess, TONIC), tonics, uses))
        if not tonics:
            break


def test_the_uses_counted_travel_in_the_save(core):
    """Two sips, saved at the save point and loaded from the title: the
    two counted come back from the SRAM, as RM2k's `item_usage`."""
    if core_name(core) == "bsnes":
        pytest.skip("bsnes keeps the SRAM between tests and does not let it be cleared")
    sess = choice_for(the_whole_camp(core, SMALL_TRICK), TONIC)
    try:
        for _ in range(2):
            press(sess, "a", 20)
        assert used(sess, TONIC) == 2
        for _ in range(3):
            if not sess.byte("menu_open"):
                break
            press(sess, "b", TITLE_HEADROOM)
        sess.run(2)
        # From above the fire-eater, (6, 8), back to the landing.
        step(sess, "right", 5)
        sess.walk_until_blocked("right")
        assert sess.cell() == CAMP_LANDING, sess.cell()
        save_at_the_camp(sess, 0)
        load(sess, 0)
        assert (count(sess, TONIC), used(sess, TONIC)) == (1, 2)
    finally:
        forget_saves(sess)


# --- the material ---------------------------------------------------------------


def grown(sess, actor):
    """What the materials added to the actor: its row of `FAR_GROWTH`,
    six signed words."""
    from battle import exp_slot
    k = exp_slot(sess, actor)
    length = sess.symbol("GROWTH_BYTES")
    b = sess.console.ram((sess.symbol("FAR_GROWTH") & 0x1FFFF) + length * k, length)
    words = [b[i] | (b[i + 1] << 8) for i in range(0, length, 2)]
    return [w - 0x10000 if w & 0x8000 else w for w in words]


def test_the_pill_raises_agility_and_is_used_up(core):
    """taro's, on 2026-10-04: "no puedo usar la Agility Pill en general".
    On Wren, standing: one more agility for good, and one pill spent."""
    sess = choice_for(the_whole_camp(core), PILL)
    use_on(sess, WREN)
    assert grown(sess, WREN)[-1] == 1
    assert count(sess, PILL) == 1


def test_the_pill_is_no_use_to_the_fallen(core):
    sess = choice_for(the_whole_camp(core, BIG_FINISH), PILL)
    use_on(sess, BARTHOLOMEW)
    assert grown(sess, BARTHOLOMEW)[-1] == 0
    assert count(sess, PILL) == 2


# --- the actor choice itself ------------------------------------------------------


def test_the_choice_looks_the_same_on_reentering(core):
    """The choice entering straight from the list, and again after going
    back with B, the same golden. What broke it in A Blurred Line was the
    list's last row, grey —here the Acorn—: `slot_rect_upload` read the
    bytes per row in sixteen bits, and the high byte kept the last letter's
    grey, so the first row uploaded 256 bytes too many."""
    sess = choice_for(the_whole_camp(core, SMALL_TRICK), HARDTACK)
    compare(sess, "heal-choice", core, "the choice, straight from the list")
    press(sess, "b", TITLE_HEADROOM)
    press(sess, "a", TITLE_HEADROOM)
    compare(sess, "heal-choice", core, "the choice, entered again")


def test_the_choice_shows_each_ones_sp(core):
    """The wine's choice: the SP of each row under its HP, Ossie's at 0
    —taro's case of 2026-11-01: with the SP out of sight, whom the wine was
    for was a guess—; the bar on the last row, whose fourth line goes down
    to the screen's last lines; and the wine on Ossie, his new SP on the
    panel at once and no wine left."""
    sess = choice_for(the_whole_camp(core), WINE)
    compare(sess, "sp-choice", core, "the wine's choice, the whole camp")
    for _ in range(3):
        press(sess, "down")
    compare(sess, "choice-sp-full-party", core, "the bar on the last row")
    press(sess, "up")
    press(sess, "a", 20)
    assert sp(sess, OSSIE) == 10
    compare(sess, "sp-choice-wine", core, "after the wine, Ossie's new SP")


def test_the_choice_with_the_hardtack_on_the_second(core):
    """The actor choice as RM2k's `Scene_ActorTarget`: the item's name and
    how many are left, and the bar on the party's second row."""
    sess = choice_for(the_whole_camp(core, SMALL_TRICK), HARDTACK)
    press(sess, "down")
    compare(sess, "choice-hardtack", core, "the choice, the bar on Bartholomew")
