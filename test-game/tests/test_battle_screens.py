"""The battle screen, and the map it gives back.

Each capture is the arena's battle after a path the player takes through
its menus, driven with `battle.Fight`: the screen is captured once its
mode is the one looked at and a few frames have let the text settle, not
on a frame counted from the boot, so a change in how long the way there
takes does not move them.

    battle              the Swarm —four Wasps over the backdrop its
                        `EnemyEncounter` names— and the team's band, with
                        the commands
    battle-white        Attack, and the cursor on the third Wasp
    battle-sentry       the Sentry, one enemy over the backdrop the arena's
                        node names: the other path to a backdrop
    battle-item         the Quartermaster's items, in two columns, with the
                        description above: the Potion and the Bread, and
                        not the Gate Key
    battle-item-white   the Bread chosen, and the cursor on Mira
    battle-skill        Kael's skills, Cleave and Weaken, with their cost
    battle-skill-two    the cursor on Weaken: another description above
    battle-skill-white  Mira's Mend, whose scope is an ally: the cursor on
                        the party
    return-<n>          the Sentry fought to the end, and the arena <n>
                        ticks after the battle: the victory branch's box
                        over the map, which the battle took its tiles and
                        tilemaps from

They were A Blurred Line's `test_battle_golden.py`, of its test pages
`battle`, `battle-droid`, `battle-item` and `return-window`, until
2026-11-29.
"""

import pytest

from rm2k_snes_harness import golden

from battle import Fight, fight
from play import boot

SENTRY, SWARM, QUARTERMASTER = 18, 24, 26
# The frames a mode is given to draw itself whole before its capture.
SETTLE = 30


def opened(core, x):
    sess = boot(core)
    fight(sess, x)
    f = Fight(sess)
    f.wait("COMMAND")
    sess.console.run(SETTLE)
    return sess, f


def settled(sess, f, mode):
    f.wait(mode)
    sess.console.run(SETTLE)
    return sess.image()


def command(f, name):
    for _ in range(5):
        f.play_frames("up")
    for _ in range(f.command(name)):
        f.play_frames("down")
    f.play_frames()


def test_the_swarm(core):
    """With the battle's texts past the 255th: in a played cartridge they
    started past it, the one-byte table that named them drew another four
    one on top of the other, and the menu was unreadable. The test game's
    items, more than 255, put them there, which A Blurred Line's
    `battle-texts-far` did with `test-special`'s `--text-padding` until
    2026-11-30."""
    sess, f = opened(core, SWARM)
    assert sess.symbol("BA_TXT_BASE") > 255, (
        "the battle's texts start at %d: this golden no longer looks at "
        "texts past the 255th" % sess.symbol("BA_TXT_BASE"))
    golden("battle", sess.image(), core)


def test_the_swarm_target(core):
    sess, f = opened(core, SWARM)
    command(f, "ATTACK")
    f.wait("TARGET")
    f.play_frames("down")
    f.play_frames("down")
    golden("battle-white", settled(sess, f, "TARGET"), core)


def test_the_sentry(core):
    sess, f = opened(core, SENTRY)
    golden("battle-sentry", sess.image(), core)


@pytest.mark.parametrize("name", ["battle-item", "battle-item-white"])
def test_the_items(core, name):
    sess, f = opened(core, QUARTERMASTER)
    command(f, "USE")
    image = settled(sess, f, "ITEM")
    if name == "battle-item-white":
        f.play_frames("right")
        f.play_frames()
        f.wait("ACTOR")
        f.play_frames("down")
        image = settled(sess, f, "ACTOR")
    golden(name, image, core)


@pytest.mark.parametrize("name", ["battle-skill", "battle-skill-two",
                                  "battle-skill-white"])
def test_the_skills(core, name):
    sess, f = opened(core, SENTRY)
    if name == "battle-skill-white":
        f.give_command(("defend",))
        f.wait("COMMAND")
    command(f, "SKILL")
    image = settled(sess, f, "SKILL")
    if name == "battle-skill-two":
        f.play_frames("right")
        image = settled(sess, f, "SKILL")
    if name == "battle-skill-white":
        f.play_frames()
        image = settled(sess, f, "ACTOR")
    golden(name, image, core)


@pytest.mark.parametrize("ticks", (30, 100))
def test_the_return(core, ticks):
    """The battle fought to the end: the map is what the ROM puts back of
    everything the battle took —the window's tiles and its two tilemaps—,
    with the victory branch's first box up. The battle costs no tick, so
    tick N after it is the same whatever it lasted."""
    sess, f = opened(core, SENTRY)
    f.play_out()
    f.close()
    sess.run(ticks)
    golden("return-%d" % ticks, sess.image(), core)
