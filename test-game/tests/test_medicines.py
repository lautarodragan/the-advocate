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
barrel's Tonic has three sips; the stillroom shelf, left of above the
fire-eater, two Still Draughts, whose skill rolls nothing, so what it heals
says who cast it. The fire-eater's small trick hurts everyone and his big
finish knocks Bartholomew out; the wasp nest is a battle to see a pill's
agility in, and the save point a save for it to travel in.

All in hardware frames: with the menu open `ticks` does not advance.

A Blurred Line's `test_menu_heal_drawing.py`, `test_menu_special_items.py`,
`test_item_uses.py` and `test_materials.py`, in the ports, until
2026-11-30, where the party, the HP and the inventory came from test pages
or were written in RAM, and the item of three uses was a copy of the ROM
with a byte changed; and who casts, told there by the mean of five heals
with a caster put at level 50 in RAM, and the pill before a battle and
before a save, with the ROM's save reset by hand.
"""

from battle import exp_and_level, hp, sp
from play import (BIG_FINISH, SMALL_TRICK, TITLE_HEADROOM, CAMP_LANDING,
                  close_the_boxes, forget_saves, load, open_the_pause_menu,
                  playing, save_at_the_camp, step, talk, the_whole_camp)
import pytest
from rm2k_snes_harness import core_name
import rules
from screens import compare, press, settle
from test_battle_special_items import item_id, open_the_items
from test_skills_weapons import into_the_nest

WREN, BARTHOLOMEW, OSSIE, PIM = 11, 12, 15, 16
PARTY = (WREN, BARTHOLOMEW, OSSIE, PIM)
HARDTACK, WINE, DRAUGHT, FEATHER, PILL = 269, 270, 271, 272, 273
TONIC = 291
DRAUGHT_SKILL = 57
STILL, STILL_SKILL = 304, 71
STEW = 309
LAST_ITEM = STEW


def count(sess, number):
    return sess.console.ram((sess.symbol("far_items") & 0x1FFFF) + number, 1)[0]


def carried(sess):
    return [n for n in range(1, LAST_ITEM + 1) if count(sess, n)]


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


# Who casts a special item, told apart by what it heals. The Cloudy
# Draught rolls, and each camper's range overlaps the next one's —Pim's 21
# to 25 and Bartholomew's 23 to 28—, so a heal inside Bartholomew's says
# little: the Still Draught's Still Mend rolls nothing —its variance is 0—,
# and what it heals is `20 + spirit / 4` of the caster: Bartholomew 25, Pim
# 23, Ossie and Wren 22.


def still_heal(sess, caster):
    who = fighter(sess, caster)
    low, high = rules.skill_range(STILL_SKILL, who, who)
    assert low == high, "Still Mend rolls: %d to %d" % (low, high)
    return low


def at_the_shelf(sess):
    """From above the fire-eater, (6, 8), the stillroom shelf on the left,
    and its box closed: two Still Draughts."""
    talk(sess, "left")
    close_the_boxes(sess)
    assert count(sess, STILL) == 2
    return sess


def test_the_caster_is_the_highest_level_who_may_use_it(core):
    """Wren singed, and a Still Draught on her: it heals Bartholomew's 25,
    the highest level who can act and whom its `actor_set` lets use it
    —`GetHighestLeveledActorWhoCanUse`—, and not the 22 of Wren, who is
    both the one chosen and the leader, nor Pim's 23."""
    sess = at_the_shelf(the_whole_camp(core, SMALL_TRICK))
    heals = {a: still_heal(sess, a) for a in PARTY}
    assert heals[BARTHOLOMEW] not in (heals[WREN], heals[OSSIE], heals[PIM]), heals
    choice_for(sess, STILL)
    before = hp(sess, WREN)
    sps = {a: sp(sess, a) for a in PARTY}
    use_on(sess, WREN)
    assert hp(sess, WREN) - before == heals[BARTHOLOMEW], (
        "the Still Draught healed Wren %d, and cast by each it heals %r"
        % (hp(sess, WREN) - before, heals))
    assert {a: sp(sess, a) for a in PARTY} == sps, "the draught spent SP"
    assert count(sess, STILL) == 1


def test_with_the_highest_fallen_the_caster_is_not_one_left_out(core):
    """Bartholomew knocked out cannot act, and Pim, level 8, is left out by
    the draught's `actor_set`: Ossie, level 4, casts it, and Wren gets his
    22 and not Pim's 23."""
    sess = at_the_shelf(the_whole_camp(core, SMALL_TRICK, BIG_FINISH))
    heals = {a: still_heal(sess, a) for a in PARTY}
    assert heals[OSSIE] != heals[PIM], heals
    choice_for(sess, STILL)
    before = hp(sess, WREN)
    use_on(sess, WREN)
    assert hp(sess, WREN) - before == heals[OSSIE], (
        "the Still Draught healed Wren %d, and cast by each it heals %r"
        % (hp(sess, WREN) - before, heals))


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


def out_of_the_menu(sess):
    """B until the pause menu is closed, and the hero has control."""
    for _ in range(4):
        if not sess.byte("menu_open"):
            break
        press(sess, "b", TITLE_HEADROOM)
    assert not sess.byte("menu_open"), "B did not close the menu"
    sess.until_control()


def a_pill_for_wren(core):
    """The whole camp, and a pill on Wren from the menu, back on the map
    beside Pim's cell, (6, 7)."""
    sess = choice_for(the_whole_camp(core), PILL)
    use_on(sess, WREN)
    assert grown(sess, WREN)[-1] == 1
    out_of_the_menu(sess)
    return sess


def test_the_raised_agility_is_the_battles(core):
    """What the pill adds is seen by everything that asks for a parameter,
    because `level_param` adds it: in the wasp nest's battle Wren has one
    more agility than RM2k's rule gives her for her level and her vest
    —`rules.actor`—, and the three who took nothing, the same."""
    sess = a_pill_for_wren(core)
    fight = into_the_nest(sess)
    agility = [fight.slot(k, "BA_AGI") for k in range(len(PARTY))]
    of_rm2k = [fighter(sess, a).agility for a in PARTY]
    assert agility == [of_rm2k[0] + 1] + of_rm2k[1:], (
        "the battle gave %r agility and RM2k, without the pill, %r"
        % (agility, of_rm2k))


def test_the_battle_list_offers_no_materials(core):
    """`Game_Party::IsItemUsable` with the battle open: a material, no. In
    the nest's battle Wren's list is what she may use of what the party
    carries, and the two pills are not in it."""
    sess = the_whole_camp(core)
    assert count(sess, PILL) == 2
    assert rules.items_usable_in_battle([PILL]) == []
    fight = into_the_nest(sess)
    open_the_items(fight)
    listed = [item_id(sess, fight.word(fight.s["BA_ITEM_LIST"] + 2 * n))
              for n in range(fight.byte("BA_ITEM_N"))]
    assert listed, "Wren's list is empty, and the camp carries medicines"
    assert PILL not in listed, listed
    assert set(listed) <= set(rules.items_usable_in_battle(carried(sess))), listed


def test_the_raised_agility_travels_in_the_save(core):
    """The pill on Wren, the camp's save point, and Continue from the
    title: what it added and the spent pill come back from the SRAM, as
    RM2k's `*_mod` in the save."""
    if core_name(core) == "bsnes":
        pytest.skip("bsnes keeps the SRAM between tests and does not let it be cleared")
    sess = a_pill_for_wren(core)
    try:
        # From beside Pim's cell, (6, 7), back to the landing.
        step(sess, "down")
        step(sess, "right", 5)
        sess.walk_until_blocked("right")
        assert sess.cell() == CAMP_LANDING, sess.cell()
        save_at_the_camp(sess, 0)
        load(sess, 0)
        assert grown(sess, WREN) == [0, 0, 0, 0, 0, 1], (
            "what the pill added did not come back from the SRAM: %r"
            % grown(sess, WREN))
        assert count(sess, PILL) == 1
    finally:
        forget_saves(sess)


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


# --- a medicine on the whole party -----------------------------------------------

KAEL, MIRA, TOBB = 7, 8, 9


def test_a_stew_heals_the_whole_party_and_is_spent_once(core):
    """The Camp Stew, `entire_party`, with Kael and Mira 25 HP down and
    Tobb whole: the bar is over everyone —`Scene_ActorTarget::Start`'s
    `SetIndex(-100)`— and A heals both, through `Game_Party::UseItem` with
    no target, which spends one for the whole party."""
    sess = playing(core, "party-medicine")
    sess.until("the page over", lambda: sess.switch(1401), 600)
    tops = {a: rules.maxima(a)[0] for a in (KAEL, MIRA, TOBB)}
    before = {a: hp(sess, a) for a in (KAEL, MIRA, TOBB)}
    assert before == {KAEL: tops[KAEL] - 25, MIRA: tops[MIRA] - 25,
                      TOBB: tops[TOBB]}, (before, tops)
    choice_for(sess, STEW)
    compare(sess, "stew-choice", core, "the bar over the whole party")
    press(sess, "a", 20)
    after = {a: hp(sess, a) for a in (KAEL, MIRA, TOBB)}
    assert after == {a: min(tops[a], before[a] + 20) for a in after}, after
    assert count(sess, STEW) == 1, "one stew for the whole party"
    compare(sess, "stew-choice-healed", core, "every row's HP after the stew")
