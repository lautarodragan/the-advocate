"""A skill with a physical attribute asks for a weapon that carries it.

easyrpg's `Game_Actor::IsSkillUsable`, which RM2k 2000 and 2003 share:
unless the skill has `affect_attr_defence`, each physical attribute it
carries has to be on the actor's weapon, or on the second one in the
shield's slot; otherwise the skill is grey, in the battle's list and in
the menu's, and A does not choose it. See `weapons_allow` in `rm2k-rules`,
`skill_weapon` in the converter and `ba_weapons_allow` in the runtime.

At the camp: Wren's Field Dressing, a heal the map can use, carries Cut,
which her Hunting Knife carries too. She joins with no weapon, so it is
grey; with the knife, white. The wasp nest, right of the junk dealer, is a
battle to look at it in.

A Blurred Line's `test_skills_weapons_drawing.py`, in the ports, until
2026-11-30, where the menu could not show it: ABL's skills with a physical
attribute all target enemies, grey on the map anyway.
"""

from battle import Fight
from play import (TITLE_HEADROOM, cursor_to, open_the_pause_menu, tap,
                  step, talk, the_whole_camp)
import rules
from screens import compare, press

WREN = 11
FIELD_DRESSING, KNIFE, CUT = 56, 281, 1
SKILL, EQUIP = 1, 2


def test_the_case_is_what_it_says():
    """What the rest assumes of the database."""
    attributes = rules.section("attributes")
    skill = rules.section("skills")[FIELD_DRESSING]
    knife = rules.section("items")[KNIFE]
    carried = lambda flags: [i + 1 for i, on in enumerate(flags) if on]
    assert attributes[CUT]["type"] in (0, "physical")
    assert carried(skill["attribute_effects"]) == [CUT]
    assert not skill.get("affect_attr_defence")
    assert CUT in carried(knife["attribute_set"])
    assert rules.section("actors")[WREN]["initial_equipment"].get("weapon_id", 0) == 0


def place():
    learned = [s["skill_id"] for s in rules.section("actors")[WREN]["skills"]]
    return learned.index(FIELD_DRESSING)


def with_the_knife(sess):
    """B, Equip, Wren, her weapon slot, and the knife, the list's first;
    out to the map."""
    open_the_pause_menu(sess)
    cursor_to(sess, EQUIP, "pause menu")
    press(sess, "a", TITLE_HEADROOM)
    press(sess, "a", TITLE_HEADROOM)
    press(sess, "a", 10)
    press(sess, "a", 10)
    for frames in (TITLE_HEADROOM, 60):
        press(sess, "b", frames)
    assert not sess.byte("menu_open")
    sess.run(2)
    return sess


def wrens_list_on_it(sess):
    open_the_pause_menu(sess)
    cursor_to(sess, SKILL, "pause menu")
    press(sess, "a", TITLE_HEADROOM)
    press(sess, "a", TITLE_HEADROOM)        # Wren, the first
    n = place()
    if n % 2:
        press(sess, "right")
    for _ in range(n // 2):
        press(sess, "down")
    return sess


def test_in_the_menu_without_the_knife_it_is_grey(core):
    sess = wrens_list_on_it(the_whole_camp(core))
    compare(sess, "skills-weapons-without", core, "Field Dressing without a blade")
    press(sess, "a", TITLE_HEADROOM)
    assert sess.byte("menu_open")
    compare(sess, "skills-weapons-without", core, "A on it chose nothing")


def test_in_the_menu_with_the_knife_it_is_white(core):
    sess = wrens_list_on_it(with_the_knife(the_whole_camp(core)))
    compare(sess, "skills-weapons-with", core, "Field Dressing with the knife")
    press(sess, "a", TITLE_HEADROOM)
    compare(sess, "skills-weapons-choice", core, "A on it: the actor choice")


def into_the_nest(sess):
    """From beside Pim's cell, (6, 7), right along the row to the nest's
    column and down to it, and its battle."""
    step(sess, "right", 9)
    talk(sess, "down")
    for _ in range(600):
        if sess.byte("menu_open"):
            break
        if sess.box_up():
            # In frames: the A that closes the box opens the battle, which
            # stops the clock, and a press that waited for a tick would hang.
            tap(sess, "a")
        else:
            sess.console.run(1)
    fight = Fight(sess)
    fight.wait("COMMAND")
    return fight


def test_in_battle_it_asks_for_the_knife(core):
    """Without the knife Field Dressing is grey and A does not choose it;
    with it, white, and A chooses it: it asks for whom."""
    grey, white = None, None
    for knife in (False, True):
        sess = the_whole_camp(core)
        if knife:
            with_the_knife(sess)
        fight = into_the_nest(sess)
        grey, white = sess.symbol("ITEM_GRAY"), sess.symbol("ITEM_WHITE")
        fight.open_skill_list()
        # Right along the list to it: the page that shows it scrolls in.
        for _ in range(place()):
            fight.play_frames("right")
        assert fight.byte("BA_SKILL_SEL") == place()
        sess.console.run(20)            # the text settles
        names = fight.skill_colours()
        found = [c for n, c in names.items() if n and "Field Dressing".startswith(n)]
        assert len(found) == 1, "Field Dressing is not in the list once: %r" % names
        assert found[0] == (white if knife else grey), (knife, names)
        fight.play_frames()             # A
        sess.console.run(10)
        chosen = fight.mode() != "SKILL"
        assert chosen == knife, "A on Field Dressing %s" % ("did nothing" if knife else "chose it")
