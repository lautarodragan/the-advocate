"""The pause menu's Skill at the camp: whose, on the menu, the `Scene_Skill`
list —two columns of eight rows, grey ones, a description in two lines, the
scroll—, the switch skills that close the menu, and the healing ones that
open the actor choice and stay in it.

The party is the whole camp —RM2k's four—: Wren, with
twenty-one, the first four heals —Salve, Campfire Song on the party, Second
Wind that gets the fallen up, Deep Salve that costs twelve— and Volley's
description in two lines; Bartholomew with Hearty Broth, Ladle Bash, which
targets a foe and is grey on the map, and Taste Test on himself; Ossie,
who joins worn out, with no SP, with Whistle Up, a switch skill of no
cost whose common event asks for a tune, and Forage, a switch skill of
four; and Pim, who knows none and takes the Hero's place. The fire-eater's small trick hurts them and
his big finish knocks Bartholomew out, for real.

The heals roll: what is expected is RM2k's range, `rules.skill_range`
from the caster's spirit at its level, capped at the target's maximum; the
SP are exact.

All in hardware frames: with the menu open `ticks` does not advance.

A Blurred Line's `test_menu_skills_drawing.py`, `test_menu_skills_golden.py`,
`test_switch_skills.py` and `test_healing_skills.py`, in the ports, until
2026-11-30, where the party and what each knew came from test pages.
"""

from rm2k_snes_harness import core_name, golden

from battle import exp_and_level, hp, sp
from play import (BIG_FINISH, SMALL_TRICK, TITLE_HEADROOM, cursor_to,
                  open_the_pause_menu, the_whole_camp)
import rules
from screens import compare, press

WREN, BARTHOLOMEW, OSSIE, PIM = 11, 12, 15, 16
PARTY = (WREN, BARTHOLOMEW, OSSIE, PIM)
SKILL = 1
ROWS = 8
SALVE, CAMPFIRE_SONG, SECOND_WIND, DEEP_SALVE = 31, 32, 33, 34
VOLLEY = 46
HEARTY_BROTH, LADLE_BASH, TASTE_TEST = 51, 52, 53
WHISTLE_UP, FORAGE = 54, 55
WHISTLE, FORAGING = 1755, 1756
MULLED_WINE = 270


def lists():
    """What each one knows, in its list's order: the skill's number."""
    return {a: [s["skill_id"] for s in rules.section("actors")[a].get("skills", [])]
            for a in PARTY}


def whose(sess, row):
    """B, Skill, and A on the party's row `row`: their list."""
    open_the_pause_menu(sess)
    cursor_to(sess, SKILL, "pause menu")
    press(sess, "a", TITLE_HEADROOM)
    for _ in range(row):
        press(sess, "down")
    press(sess, "a", TITLE_HEADROOM)
    assert sess.byte("menu_open")
    return sess


def to_place(sess, place):
    if place % 2:
        press(sess, "right")
    for _ in range(place // 2):
        press(sess, "down")


# --- the lists ---------------------------------------------------------------


def test_bartholomews_list(core):
    """As it opens; to the right, Ladle Bash, grey because it targets a
    foe; and below it there is no place."""
    sess = whose(the_whole_camp(core, SMALL_TRICK), 1)
    compare(sess, "skills-bartholomew", core, "Bartholomew's list")
    press(sess, "right")
    compare(sess, "skills-bartholomew-1", core, "on Ladle Bash")
    press(sess, "down")
    compare(sess, "skills-bartholomew-1", core, "down from Ladle Bash")


def test_the_list_scrolls_one_row_at_a_time(core):
    """Wren's twenty-one in eight rows of two: down, the window scrolls a row
    when the cursor leaves it at the bottom, to the last; Volley's
    description in two lines on the way; right of the last there is
    nothing; and up, the same."""
    known = lists()[WREN]
    sess = whose(the_whole_camp(core), 0)
    compare(sess, "skills-wren", core, "Wren's list")
    for _ in range(ROWS - 1):
        press(sess, "down")
    compare(sess, "skills-wren-bottom", core, "the last row in view")
    press(sess, "down")
    compare(sess, "skills-wren-scrolled", core, "a row past it: scrolled one")
    assert known.index(VOLLEY) == 2 * ROWS - 1
    press(sess, "up")
    press(sess, "right")
    compare(sess, "skills-wren-volley", core, "Volley, two lines")
    last = len(known) - 1
    press(sess, "left")                 # the left column has the last row
    for _ in range(last // 2 - (ROWS - 1)):
        press(sess, "down")
    if last % 2:
        press(sess, "right")
    compare(sess, "skills-wren-last", core, "the last")
    press(sess, "right")
    press(sess, "down")
    compare(sess, "skills-wren-last", core, "nothing right of or below the last")
    for _ in range(ROWS):
        press(sess, "up")
    compare(sess, "skills-wren-up", core, "back up, scrolled a row")


def test_without_sp_the_costly_one_is_grey(core):
    """Ossie, worn out: Whistle Up, which costs nothing, in white, and
    Forage, which costs four, grey."""
    sess = whose(the_whole_camp(core), 2)
    assert sp(sess, OSSIE) == 0, "Ossie joined with SP"
    compare(sess, "skills-ossie", core, "Ossie's list")
    press(sess, "right")
    compare(sess, "skills-ossie-1", core, "on Forage, grey")


def test_the_one_that_knows_none(core):
    """Pim: the help empty, the bar on the first row, and the arrows do
    nothing."""
    sess = whose(the_whole_camp(core), 3)
    compare(sess, "skills-empty", core, "Pim's empty list")
    for button in ("right", "down", "left", "up"):
        press(sess, button)
    compare(sess, "skills-empty", core, "the arrows did nothing")


def test_b_returns_to_the_menu_on_skill_and_to_the_map(core):
    sess = whose(the_whole_camp(core), 1)
    press(sess, "b", TITLE_HEADROOM)
    assert sess.byte("menu_open"), "B had to go back to the menu, not the map"
    assert sess.byte("title_sel") == SKILL
    compare(sess, "skills-returns-to-menu", core, "the menu, on Skill")
    press(sess, "b", 60)
    assert not sess.byte("menu_open")
    golden("skills-returns-to-map", sess.image(), core)


def test_a_fallen_one_does_not_open_their_list(core):
    """`Scene_Menu` lets Skill be chosen only for someone who can act: on
    Bartholomew, knocked out by the big finish, A does nothing and the bar
    stays; down to Ossie, his list."""
    sess = the_whole_camp(core, BIG_FINISH)
    assert hp(sess, BARTHOLOMEW) == 0, "the big finish did not knock him out"
    open_the_pause_menu(sess)
    cursor_to(sess, SKILL, "pause menu")
    press(sess, "a", TITLE_HEADROOM)
    press(sess, "down")
    press(sess, "a", TITLE_HEADROOM)
    assert sess.byte("menu_open")
    press(sess, "down")
    press(sess, "a", TITLE_HEADROOM)
    compare(sess, "skills-ossie", core, "Ossie's list, after the fallen one")


# --- switch skills -----------------------------------------------------------


def switch(sess, number):
    return sess.switch(number)


def test_whistle_up_closes_the_menu_and_its_common_event_asks(core):
    """A on Whistle Up, of no cost: the menu closes, its switch goes on and
    common event 25, which waits for it, asks which tune."""
    sess = whose(the_whole_camp(core), 2)
    press(sess, "a", TITLE_HEADROOM)
    assert not sess.byte("menu_open"), "a switch skill had to go back to the map"
    for _ in range(30):
        if sess.byte("msg_open"):
            break
        sess.run(5)
    assert sess.byte("msg_open"), "common event 25 did not open its message"
    assert sess.running_a_page()


def drink_the_wine(sess):
    """The Mulled Wine on Ossie, from the items screen: his ten SP back."""
    open_the_pause_menu(sess)
    press(sess, "a", TITLE_HEADROOM)
    carried = [n for n in range(1, 301)
               if sess.console.ram((sess.symbol("far_items") & 0x1FFFF) + n, 1)[0]]
    for _ in range(carried.index(MULLED_WINE)):
        press(sess, "down")
    press(sess, "a", TITLE_HEADROOM)
    for _ in range(PARTY.index(OSSIE)):
        press(sess, "down")
    press(sess, "a", 20)
    for _ in range(3):
        if not sess.byte("menu_open"):
            break
        press(sess, "b", TITLE_HEADROOM)
    assert not sess.byte("menu_open")
    sess.run(2)


def test_a_costly_one_spends_its_sp(core):
    """Forage costs four: with the wine's ten it can, turns 1756 on,
    leaves six and goes back to the map."""
    sess = the_whole_camp(core)
    drink_the_wine(sess)
    assert sp(sess, OSSIE) == 10
    whose(sess, 2)
    press(sess, "right")
    press(sess, "a", TITLE_HEADROOM)
    assert not sess.byte("menu_open")
    assert switch(sess, FORAGING)
    assert sp(sess, OSSIE) == 6


def test_a_grey_one_does_nothing(core):
    sess = whose(the_whole_camp(core), 2)
    press(sess, "right")
    press(sess, "a", TITLE_HEADROOM)
    assert sess.byte("menu_open")
    assert not switch(sess, FORAGING)
    assert sp(sess, OSSIE) == 0


def test_a_healing_one_is_not_a_switch(core):
    """Hearty Broth is white and no switch skill: A opens the actor choice,
    and nothing is healed yet."""
    sess = the_whole_camp(core, SMALL_TRICK)
    before = hp(sess, BARTHOLOMEW)
    whose(sess, 1)
    press(sess, "a", TITLE_HEADROOM)
    assert sess.byte("menu_open")
    assert hp(sess, BARTHOLOMEW) == before


# --- healing skills ----------------------------------------------------------


def fighter(sess, actor):
    return rules.actor(actor, level=exp_and_level(sess, actor)[1])


class Heal:
    """What a heal of `skill` by `user` on `targets` has to leave: each
    target's HP inside RM2k's range, capped, the user's SP down by the cost
    exactly, nobody else touched."""

    def __init__(self, sess, skill, user, targets):
        self.sess, self.skill, self.user, self.targets = sess, skill, user, targets
        self.low, self.high = rules.skill_range(skill, fighter(sess, user),
                                                fighter(sess, user))
        self.hp = {a: hp(sess, a) for a in PARTY}
        self.sp = {a: sp(sess, a) for a in PARTY}
        self.cost = rules.section("skills")[skill]["sp_cost"]

    def check(self):
        for actor in PARTY:
            got = hp(self.sess, actor)
            if actor in self.targets:
                top = fighter(self.sess, actor).hp_max
                low = min(top, self.hp[actor] + self.low)
                high = min(top, self.hp[actor] + self.high)
                assert low <= got <= high, (
                    "actor %d went from %d to %d HP, and RM2k's heal leaves "
                    "%d to %d" % (actor, self.hp[actor], got, low, high))
            else:
                assert got == self.hp[actor], "actor %d's HP moved" % actor
            want = self.sp[actor] - (self.cost if actor == self.user else 0)
            assert sp(self.sess, actor) == want, (
                "actor %d was left with %d SP, and RM2k says %d"
                % (actor, sp(self.sess, actor), want))


def wren_casts(sess, skill):
    whose(sess, 0)
    to_place(sess, lists()[WREN].index(skill))
    press(sess, "a", TITLE_HEADROOM)
    assert sess.byte("menu_open")
    return sess


def test_a_heal_on_an_ally_heals_in_rm2ks_range_and_stays_on_the_choice(core):
    """Salve on Bartholomew, singed: his HP inside RM2k's range and Wren's
    SP down by the cost, and the choice stays open with his new HP."""
    sess = wren_casts(the_whole_camp(core, SMALL_TRICK), SALVE)
    compare(sess, "heal-skill-salve", core, "the actor choice for Salve")
    press(sess, "down")
    heal = Heal(sess, SALVE, WREN, [BARTHOLOMEW])
    press(sess, "a", 20)
    heal.check()
    assert hp(sess, BARTHOLOMEW) > heal.hp[BARTHOLOMEW]
    assert sess.byte("menu_open")
    if core_name(core) == "snes9x":
        # The numbers are the ROM's rolls, seeded from WRAM nobody cleared:
        # the draft a-heal-from-the-menu-rolls-on-uninitialised-ram. The
        # range above holds in both cores.
        compare(sess, "heal-skill-salve-healed", core, "the choice after healing")


def test_on_someone_full_it_spends_nothing(core):
    sess = wren_casts(the_whole_camp(core), SALVE)
    before = sp(sess, WREN)
    press(sess, "down")
    press(sess, "down")
    press(sess, "a", 20)
    assert sp(sess, WREN) == before, "a heal on someone full spent SP"
    assert sess.byte("menu_open")


def test_without_the_sp_a_second_use_does_nothing(core):
    """Deep Salve costs twelve: Wren's sixteen pay for one, on Ossie, and
    the second, with four left, is refused."""
    sess = the_whole_camp(core, SMALL_TRICK)
    assert sp(sess, WREN) == 16
    wren_casts(sess, DEEP_SALVE)
    for _ in range(PARTY.index(BARTHOLOMEW)):
        press(sess, "down")
    heal = Heal(sess, DEEP_SALVE, WREN, [BARTHOLOMEW])
    press(sess, "a", 20)
    heal.check()
    assert sp(sess, WREN) == 4
    press(sess, "down")                 # Ossie, singed too
    before = hp(sess, OSSIE)
    press(sess, "a", 20)
    assert hp(sess, OSSIE) == before, "a second Deep Salve healed without the SP"
    assert sp(sess, WREN) == 4


def test_a_heal_on_the_party_heals_everyone_once_for_its_sp(core):
    """Campfire Song: the bar over everyone, and A heals each standing one,
    each its own roll, for one cost."""
    sess = wren_casts(the_whole_camp(core, SMALL_TRICK), CAMPFIRE_SONG)
    compare(sess, "heal-skill-campfire", core, "the bar over everyone")
    standing = [a for a in PARTY if hp(sess, a) > 0]
    heal = Heal(sess, CAMPFIRE_SONG, WREN, standing)
    press(sess, "a", 20)
    heal.check()
    if core_name(core) == "snes9x":
        # The numbers are the ROM's rolls, seeded from WRAM nobody cleared:
        # the draft a-heal-from-the-menu-rolls-on-uninitialised-ram. The
        # range above holds in both cores.
        compare(sess, "heal-skill-campfire-healed", core, "the choice after healing")


def test_a_heal_on_oneself_has_the_bar_on_the_user(core):
    """Bartholomew's Taste Test: the bar on his row, which the arrows do
    not move, and A heals him."""
    sess = whose(the_whole_camp(core, SMALL_TRICK), 1)
    to_place(sess, lists()[BARTHOLOMEW].index(TASTE_TEST))
    press(sess, "a", TITLE_HEADROOM)
    compare(sess, "heal-skill-taste", core, "the bar on Bartholomew")
    press(sess, "up")
    compare(sess, "heal-skill-taste", core, "up did not move it")
    heal = Heal(sess, TASTE_TEST, BARTHOLOMEW, [BARTHOLOMEW])
    press(sess, "a", 20)
    heal.check()


def test_a_skill_that_cures_death_raises_the_fallen(core):
    """Second Wind on Bartholomew, knocked out by the big finish: up, with
    what RM2k's range says, capped."""
    sess = wren_casts(the_whole_camp(core, BIG_FINISH), SECOND_WIND)
    for _ in range(PARTY.index(BARTHOLOMEW)):
        press(sess, "down")
    heal = Heal(sess, SECOND_WIND, WREN, [BARTHOLOMEW])
    press(sess, "a", 20)
    heal.check()
    assert hp(sess, BARTHOLOMEW) > 0


def test_a_heal_does_not_raise_the_fallen(core):
    """Salve does not cure death: Bartholomew stays down and no SP go."""
    sess = wren_casts(the_whole_camp(core, BIG_FINISH), SALVE)
    before = sp(sess, WREN)
    for _ in range(PARTY.index(BARTHOLOMEW)):
        press(sess, "down")
    press(sess, "a", 20)
    assert hp(sess, BARTHOLOMEW) == 0
    assert sp(sess, WREN) == before


def test_b_goes_back_to_the_list_where_it_was(core):
    sess = wren_casts(the_whole_camp(core), SECOND_WIND)
    press(sess, "b", TITLE_HEADROOM)
    assert sess.byte("menu_open")
    compare(sess, "heal-skill-back", core,
            "B from the choice, the cursor on Second Wind")
