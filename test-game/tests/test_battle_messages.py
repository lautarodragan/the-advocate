"""The battle's messages that could not fit in one row.

The battle builds its messages by gluing pieces —the name, the term, the
item, the skill's `using_message1`— and RM2k writes them in a 320-pixel
window. Until 2026-10-02 what went past the row kept being written in the
cell below; the console splits them at the spaces, each RM2k row on its
own, measured in pixels with the font's advances since 2026-10-03. The
rule is `wrap`, in `battle.py`; here it is held to its cases, and the
Medic's Elixir message —an item's line and the raised one's— is read from
the screen.

They were A Blurred Line's `test_battle.py`'s, with its long item names,
until 2026-11-30.
"""

from battle import Fight, fight, lines, wrap
from play import boot
from rm2k_snes_harness import engine
import rules

KAEL, MIRA = 7, 8
MEDIC = 30
ELIXIR = 8


def test_the_wrapping_rule():
    # With a six-pixel font, thirty-one letters.
    fixed = [6] * 96
    assert wrap("Kael has absorbed the enemy aura!", fixed, 186) == [
        "Kael has absorbed the enemy", "aura!"]
    assert wrap("x" * 40, fixed, 186) == ["x" * 31, "x" * 9]
    assert wrap("Kael attacks the enemy", fixed, 186) == [
        "Kael attacks the enemy"]
    # And with the game's font, what fits in the window.
    assert wrap("Kael Elixir is used.") == ["Kael Elixir is used."]


def until_the_message_of(sess, f, kind, limit=1500):
    for _ in range(limit):
        if f.mode() == "MESSAGE" and f.byte("BA_MTYPE") == sess.symbol(kind):
            sess.console.run(2)
            assert f.byte("BA_MTYPE") == sess.symbol(kind)
            return
        sess.console.run(1)
    raise AssertionError("the battle showed no message of %s" % kind)


def test_the_elixir_message_is_rm2ks_rows(core):
    """"<who> <item><use_item>" and "<raised><revived>", each split as
    `wrap` says, from the window's first row."""
    sess = boot(core)
    fight(sess, MEDIC)
    f = Fight(sess)
    f.wait("COMMAND")
    for _ in range(f.command("USE")):
        f.play_frames("down")
    f.play_frames()
    f.wait("ITEM")
    for _ in range(f.item_place(ELIXIR)):
        f.play_frames("right")
    f.play_frames()
    assert f.mode() == "ACTOR"
    f.play_frames()
    f.give_command(("attack", 0))       # Tobb: Mira is down
    until_the_message_of(sess, f, "BA_MSG_ITEM")
    terms = rules.terms()
    used = "%s %s%s" % (rules.actor(KAEL).name,
                        rules.section("items")[ELIXIR]["name"],
                        terms.get("use_item", ""))
    expected = wrap(used) + wrap(rules.actor(MIRA).name
                                 + terms.get("revived", ""))
    seen = lines(sess, engine.BA_MSG_ROW1, len(expected))
    assert [r.strip() for r in seen] == [r.strip() for r in expected], (
        "the screen says %r and RM2k %r" % (seen, expected))


def test_a_skills_using_line_is_rm2ks_rows(core):
    """"<who><using_message1>": the Oracle's Sense, from the window's first
    row, and the row it does not use empty."""
    from test_troop import ORACLE, SENSE, open_the_list
    sess = boot(core)
    fight(sess, ORACLE)
    f = Fight(sess)
    f.wait("COMMAND")
    sense, _ = open_the_list(sess, f)
    f.give_command(("skill", sense))
    until_the_message_of(sess, f, "BA_MSG_SKILL")
    skill = rules.section("skills")[SENSE]
    assert not skill["using_message2"]
    expected = wrap(rules.actor(KAEL).name + skill["using_message1"])
    expected += [""] * (2 - len(expected))
    seen = lines(sess, engine.BA_MSG_ROW1, len(expected))
    assert [r.strip() for r in seen] == [r.strip() for r in expected], (
        "the screen says %r and RM2k %r" % (seen, expected))
