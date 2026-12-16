"""A switch skill for the map is grey in battle, and A does not choose it.

easyrpg's `Algo::IsSkillUsable`, in battle: a `switch` skill is usable only
with `occasion_battle`. RM2k 2000's battle lists every skill the actor knows
anyway —`Window_Skill::CheckInclude`—, so a switch skill for the map is
there, grey —`Window_Skill::CheckEnable`—, and A on it only sounds the
buzzer —`Scene_Battle::SkillSelected`—. See `usable_in_battle` in
`rm2k-snes-battle`, `skill_in_battle` in the converter and
`ba_skill_reaches` in the runtime; until 2026-10-20 the battle looked only
at the SP and the weapons, and a map's switch skill came out white, and
chosen, turned its switch on.

The arena's Herald teaches Kael Recall, a switch skill for the map, and
Rally, one for battle, and Homeward and Bolt Hole, a teleport and an
escape skill, and calls the Sentry. The golden is Kael's list, with Recall,
Homeward and Bolt Hole grey next to a white Rally.

A teleport or escape skill is never usable in battle —`Algo::IsSkillUsable`
says no to both types there—, and RM2k 2000 lists it all the same, grey;
until 2026-12-15 the battle left both out of the list, and Zounds' Teleport
was not in its party's.

It was A Blurred Line's `test_battle_map_only_skills.py`, on Emily's Change
Tape and Play Radio and a test page, until 2026-11-30.
"""

from rm2k_snes_harness import golden

from battle import Fight, fight
from play import boot
import rules

HERALD = 29
RECALL, RALLY = 23, 24
HOMEWARD, BOLT_HOLE = 72, 73


def test_the_database_is_what_it_says():
    skills = rules.section("skills")
    for s in (RECALL, RALLY):
        assert skills[s]["type"] == "switch"
    assert skills[HOMEWARD]["type"] == "teleport"
    assert skills[BOLT_HOLE]["type"] == "escape"
    assert not skills[RECALL]["occasion_battle"]
    assert skills[RALLY]["occasion_battle"]


def colour_of(names, skill):
    name = rules.section("skills")[skill]["name"]
    found = [c for n, c in names.items() if n and name.startswith(n)]
    assert len(found) == 1, "%s is not in the list once: %r" % (name, names)
    return found[0]


def place_of(names, skill):
    """The skill's place in the list: its rows, in order, without the help
    window's text, which the text layer holds by reference too."""
    every = [s["name"] for s in rules.section("skills").values()]
    rows = [n for n in names if n and any(e.startswith(n) for e in every)]
    name = rules.section("skills")[skill]["name"]
    return [k for k, n in enumerate(rows) if name.startswith(n)][0]


def test_recall_is_grey_and_a_does_not_choose_it(core):
    """Kael's list: Recall grey, Rally white —he has the SP for it—. A on
    Recall leaves the list open, and after a turn of defending its switch
    is still off: chosen, it turned on when his turn came."""
    sess = boot(core)
    fight(sess, HERALD)
    f = Fight(sess)
    f.wait("COMMAND")
    skills = rules.section("skills")
    assert f.combatant_sp(0) >= skills[RALLY]["sp_cost"]
    grey, white = sess.symbol("ITEM_GRAY"), sess.symbol("ITEM_WHITE")
    names = f.open_skill_list()
    assert colour_of(names, RALLY) == white
    golden("battle-map-only-skills", sess.image(), core)
    assert colour_of(names, RECALL) == grey
    for skill in (HOMEWARD, BOLT_HOLE):
        assert colour_of(names, skill) == grey, (
            "%s is listed grey, as RM2k 2000 lists it"
            % rules.section("skills")[skill]["name"])
    place = place_of(list(names), RECALL)
    for _ in range(place // 2):
        f.play_frames("down")
    if place % 2:
        f.play_frames("right")
    assert f.byte("BA_SKILL_SEL") == place
    f.play_frames()
    f.play_frames("left", 10)
    assert f.mode() == "SKILL", "A chose a grey Recall"
    f.play_frames("b", 10)
    f.give_command(("defend",))
    for _ in range(2):
        f.give_command(("defend",))
    f.run_turn()
    assert not f.switch(skills[RECALL]["switch_id"])
