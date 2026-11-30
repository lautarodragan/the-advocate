"""The battle's skills list **longer than the window**.

The screen shows five rows of two —`BA_SKILL_ROWS` by `BA_SKILL_COLUMNS`,
in the bottom strip, like RM2k—. Until 2026-10-04 the list did not scroll:
it gathered 16 at most, showed 14, the last two were chosen without seeing
them and from the 17th onwards they were not there. No other list in the
battle tests goes past the window, so without these nobody runs the
scrolling.

In RM2k the window is a two-column `Window_Selectable`: up and down move
one row at a time, and when the cursor goes out of what is visible the
window scrolls **just enough** to show it —EasyRPG's `UpdateCursorRect`—,
so the cursor stays at the edge.

The place is the arena's Scholar: Kael learns every skill the game has
—sixteen more than his two—, his SP are filled, and the Sentry comes. Kael
leads, so the list is his on the first command.

They were A Blurred Line's `test_long_list.py`, on `test-special`'s test
page `battle` with Talan's skills written to RAM, until 2026-11-30.
"""

import pytest

from rm2k_snes_harness import golden

from battle import (Fight, Symbols, fight, in_the_rom, knows, skill_id,
                    skill_slots)
from play import boot

SCHOLAR = 34
KAEL = 7
# The place in the list each test chooses: well past the window's ten, so
# the window has scrolled to show it.
FAR = 13
# The frames after the last press: the text layer composes one row a frame.
SETTLE = 40


def opened(core):
    sess = boot(core)
    fight(sess, SCHOLAR)
    f = Fight(sess)
    f.wait("COMMAND")
    f.play_frames("down")
    f.play_frames()
    f.wait("SKILL")
    return sess, f


def kaels_list(sess):
    """The RM2k numbers of the skills Kael's list has to show, in order: the
    pairs he knows in the order of their slot —other fighters teach him
    skills too, so he has pairs he does not know here—, minus the ones the
    battle does not offer —`skill_pair_k` at $FF—. The `k` comes from the cartridge's table,
    as in `skill_id`: what is tested is which place is chosen, not how the
    list is built."""
    with open(sess.cartridge.rom, "rb") as file:
        rom = file.read()
    base = in_the_rom(Symbols(sess)["skill_pair_k"])
    slots = sorted(r for (actor, skill), r in skill_slots(sess).items()
                   if actor == KAEL and knows(sess, actor, skill))
    ks = [rom[base + r] for r in slots]
    return [skill_id(sess, k) for k in ks if k != 0xFF]


def go_to(f, place):
    """The cursor from where it is to `place`, a row at a time and with a
    left or right for the column, as someone playing would."""
    current = f.byte("BA_SKILL_SEL")
    rows = place // 2 - current // 2
    for _ in range(abs(rows)):
        f.play_frames("down" if rows > 0 else "up")
    if place % 2 != f.byte("BA_SKILL_SEL") % 2:
        f.play_frames("right" if place % 2 else "left")
    assert f.byte("BA_SKILL_SEL") == place, (
        "the cursor had to reach place %d and is at %d"
        % (place, f.byte("BA_SKILL_SEL")))


def chosen(sess, f):
    """A on the list, and the `k` recorded for the one giving the command.
    `BA_ACTOR` is read **before**: a skill that asks for no target passes
    the command to the next one on the same frame."""
    actor = f.byte("BA_ACTOR")
    f.play_frames()
    return sess.console.ram(Symbols(sess)["BA_ACC_SKILL"] + actor, 1)[0]


def test_kaels_list_overflows_the_window(core):
    """What makes the others make sense: with the Scholar's lessons, Kael's
    list goes past the ten that fit in the window."""
    sess, f = opened(core)
    assert len(kaels_list(sess)) > FAR + 2


def test_choosing_one_past_the_window_uses_it(core):
    """With the cursor on place 13, A records that skill, and not another.
    Red before the scrolling: the cursor did not go past what was
    gathered."""
    sess, f = opened(core)
    expected = kaels_list(sess)[FAR]
    go_to(f, FAR)
    assert skill_id(sess, chosen(sess, f)) == expected


def test_choosing_the_last_uses_the_last(core):
    sess, f = opened(core)
    listing = kaels_list(sess)
    go_to(f, len(listing) - 1)
    assert skill_id(sess, chosen(sess, f)) == listing[-1]


# The list just opened; the cursor on place 13, on the last row; on the
# last; and back up to 13 after going all the way down, which leaves it on
# the **first** row: what tells scrolling just enough from scrolling by
# pages.
LONG_LISTS = (
    ("battle-skill-long", ()),
    ("battle-skill-long-middle", (FAR,)),
    ("battle-skill-long-down", (-1,)),
    ("battle-skill-long-rises", (-1, FAR)),
)


@pytest.mark.parametrize("name,places", LONG_LISTS,
                         ids=[n for n, _ in LONG_LISTS])
def test_the_long_list(core, name, places):
    sess, f = opened(core)
    last = len(kaels_list(sess)) - 1
    for place in places:
        go_to(f, last if place < 0 else place)
    sess.console.run(SETTLE)
    golden(name, sess.image(), core)
