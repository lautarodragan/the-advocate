"""Experience and level: what a battle leaves, and what a level brings.

It does not settle for "it went up": `experience.py` is easyrpg's
`Game_Actor::CalculateExp`, `ChangeExp` and `ChangeLevel`, and the console
has to end up with **the same number** of experience and the same level.
The curve is computed by the converter and travels in the cartridge, so
what is covered is that the ROM reads it right, adds right and levels up
when it has to.

The annex's fighters, each with what RM2k's own commands set up:

    the Undertaker  Mira fallen, and the Sentry: its experience to the
                    living alone
    the Sage        Kael at level 50, 10 short of RM2k's 999999: the
                    experience caps, and the level stays
    the Healer      Kael up to level 10 and a `FullHeal`, with no battle:
                    the maximum of the level he has; and saved, the
                    experience comes back from the SRAM
    the Assessor    Kael at level 10 in battle: the parameters of that
                    level; and Tobb up three, learning a skill a level

They were A Blurred Line's `test_experience_drawing.py`'s, with the
experience written to RAM, until 2026-11-30.
"""

import pytest

from battle import (Fight, Symbols, check_turns, exp_and_level, hp, knows,
                    sp, talk, to_the_annex, until_the_battle)
from play import boot, forget_saves, go_home, load, save_at_the_camp, \
    to_the_camp
from rm2k_snes_harness import core_name, engine
import experience
import rules

KAEL, MIRA, TOBB = 7, 8, 9
TEAM = (KAEL, MIRA, TOBB)
UNDERTAKER, SAGE, HEALER, ASSESSOR = 36, 38, 8, 12
SENTRY_TROOP, GEM = 4, 19


def at_the_annex(core, x):
    sess = boot(core)
    to_the_annex(sess)
    talk(sess, x)
    return sess


def into_the_battle(sess):
    until_the_battle(sess)
    f = Fight(sess)
    f.wait("COMMAND")
    return f


def win(sess, f):
    """The battle fought to the end and closed, its books kept: the actors
    left standing."""
    check_turns(f.play_out(30))
    assert f.byte("BA_RESULT") == engine.VICTORY
    alive = {a for k, a in enumerate(TEAM) if f.combatant_hp(k) > 0}
    f.close()
    return alive


def test_each_actor_starts_with_the_experience_of_its_level(core):
    """`Game_Actor`'s constructor: `ChangeLevel(initial_level)` leaves the
    experience at `GetBaseExp()`, not zero."""
    sess = boot(core)
    to_the_annex(sess)
    for actor in TEAM:
        a = experience.actor(actor)
        expected = (experience.initial_exp(a), experience.initial_level(a))
        assert expected[0] > 0
        assert exp_and_level(sess, actor) == expected, actor


def test_winning_gives_the_troops_experience_to_the_living(core):
    """The troop's sum **to each** living actor, and nothing to the fallen
    Mira."""
    sess = at_the_annex(core, UNDERTAKER)
    f = into_the_battle(sess)
    before = {a: exp_and_level(sess, a) for a in TEAM}
    alive = win(sess, f)
    gained = experience.troop_exp(SENTRY_TROOP)
    assert MIRA not in alive and alive, "the case needs Mira down"
    for actor in TEAM:
        exp, level = before[actor]
        if actor in alive:
            level, exp = experience.add_exp(experience.actor(actor), level,
                                            exp, gained)
        assert exp_and_level(sess, actor) == (exp, level), actor


def test_the_experience_and_the_level_cap_at_rm2ks(core):
    """RM2k's `MaxExpValue()`, 999999, and `GetMaxLevel()`: Kael at the top
    level, 10 short, wins 20 —a 24-bit sum with a carry between two
    halves— and is left at 999999 and the same level."""
    sess = at_the_annex(core, SAGE)
    f = into_the_battle(sess)
    a = experience.actor(KAEL)
    cap = experience.max_level(a)
    assert exp_and_level(sess, KAEL) == (experience.EXP_MAX - 10, cap)
    assert KAEL in win(sess, f)
    assert exp_and_level(sess, KAEL) == (experience.EXP_MAX, cap)


def healed(core):
    sess = at_the_annex(core, HEALER)
    for _ in range(20):
        if sess.has_control():
            break
        sess.press("a")
    return sess


def test_full_heal_fills_up_to_the_current_levels_maximum(core):
    """`FullHeal` is `SetHp(GetMaxHp())`, and the maximum is that of the
    level the actor has, not the starting one's."""
    sess = healed(core)
    at_10 = rules.actor(KAEL, level=10)
    assert exp_and_level(sess, KAEL)[1] == 10
    assert (hp(sess, KAEL), sp(sess, KAEL)) == (at_10.hp_max, at_10.sp_max)
    assert at_10.hp_max != rules.actor(KAEL).hp_max


def test_the_experience_travels_in_the_save(core):
    """`FAR_EXP` in `save_table`: saved at the camp, reset, loaded. In
    snes9x alone, the save forgotten afterwards, as `test_save.py`."""
    if core_name(core) == "bsnes":
        pytest.skip("bsnes keeps the SRAM between tests and does not let it "
                    "be cleared")
    sess = healed(core)
    try:
        saved = exp_and_level(sess, KAEL)
        go_home(sess)
        to_the_camp(sess)
        save_at_the_camp(sess)
        load(sess)
        assert exp_and_level(sess, KAEL) == saved
    finally:
        forget_saves(sess)


def test_the_battle_uses_the_current_levels_parameters(core):
    """`GetBaseMaxHp` and its sisters read the curve **at the level the
    actor has**: Kael at 10, the Assessor's, against his starting 5."""
    sess = at_the_annex(core, ASSESSOR)
    f = into_the_battle(sess)
    s = Symbols(sess)
    d = s["BA_ONE"]
    fields = {"hp_max": "BA_HPMAX", "sp_max": "BA_SPMAX", "attack": "BA_ATK",
              "defense": "BA_DEF", "spirit": "BA_SPI", "agility": "BA_AGI"}
    from_the_rom = {k: f.word(d + s[v]) for k, v in fields.items()}
    at_10, at_5 = rules.actor(KAEL, level=10), rules.actor(KAEL)
    assert from_the_rom == {k: getattr(at_10, k) for k in fields}
    assert all(getattr(at_10, k) != getattr(at_5, k) for k in fields)


def test_levelling_up_teaches_the_skills_of_each_level_passed(core):
    """Tobb, 5 short of 6, wins the Gem's 610: up three at once, to 8, and
    learns those of 6, 7 and 8, and not that of 9."""
    sess = at_the_annex(core, ASSESSOR)
    f = into_the_battle(sess)
    teaches = {s["level"]: s["skill_id"]
               for s in rules.section("actors")[TOBB]["skills"]}
    exp, level = exp_and_level(sess, TOBB)
    assert level == 5
    for lv in (6, 7, 8, 9):
        assert not knows(sess, TOBB, teaches[lv])
    assert TOBB in win(sess, f)
    gained = experience.troop_exp(GEM)
    assert experience.add_exp(experience.actor(TOBB), 5, exp, gained) == (
        8, exp + gained)
    assert exp_and_level(sess, TOBB) == (exp + gained, 8)
    for lv in (6, 7, 8):
        assert knows(sess, TOBB, teaches[lv]), lv
    assert not knows(sess, TOBB, teaches[9])


# --- what is seen ---------------------------------------------------------------------
#
# The level, the experience and the maximum HP of the pause menu are
# composed by the ROM, and compared against their goldens: Kael at level 10
# —two digits, and a maximum that is not the starting one— and at the top,
# where `GetNextExp` gives -1 and RPG_RT writes dashes, which no starting
# level goes through; Mira and Tobb at their starting 5 beside him. And the
# slot screen shows the leader's level **of the saved game**: saved at 10,
# read after a reset from the title, where nothing but the SRAM has it.
ELDER = 6


def menu_after(core, x):
    sess = at_the_annex(core, x)
    for _ in range(20):
        if sess.has_control():
            break
        sess.press("a")
    sess.choose("b")
    sess.screen_up()
    return sess


def test_the_menu_shows_the_level_and_the_current_maximum(core):
    from rm2k_snes_harness import golden
    sess = menu_after(core, HEALER)
    golden("menu-level-10", sess.image(), core)


def test_the_menu_shows_dashes_at_the_top_level(core):
    from rm2k_snes_harness import golden
    a = experience.actor(KAEL)
    sess = menu_after(core, ELDER)
    level = exp_and_level(sess, KAEL)[1]
    assert level == experience.max_level(a)
    assert experience.next_exp(a, level) == -1
    golden("menu-top-level", sess.image(), core)


def test_the_slot_shows_the_level_that_save_had(core):
    """In snes9x alone, the save forgotten afterwards."""
    from rm2k_snes_harness import golden
    from play import CONTINUE, TITLE_HEADROOM, cursor_to, screen_opened, tap
    if core_name(core) == "bsnes":
        pytest.skip("bsnes keeps the SRAM between tests and does not let it "
                    "be cleared")
    sess = healed(core)
    try:
        go_home(sess)
        to_the_camp(sess)
        save_at_the_camp(sess)
        sess.reset()
        sess.console.run(TITLE_HEADROOM)
        cursor_to(sess, CONTINUE, "title")
        for _ in range(4):
            tap(sess, "a")
            if screen_opened(sess):
                break
        sess.screen_up()
        golden("slots-saved-level-10", sess.image(), core)
    finally:
        forget_saves(sess)
