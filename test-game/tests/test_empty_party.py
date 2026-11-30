"""The empty party, as in RM2k.

A game can start with nobody in the party —Sunset Over Imdahl and Desert
Nightmare do— or be left with nobody by `ChangePartyMembers`. RM2k —read in
EasyRPG Player's `Game_Player::ResetGraphic` and `Scene_Menu`— does not draw
the hero and changes nothing else: the invisible hero walks; the menu opens,
with Item, Skill and Equip greyed out, and the game can be saved.

The tester's `party-empty` takes the Hero, the only one, out of the party;
`party-empty-enters` takes him out, waits a second and brings Wren in. A
start with nobody is the database's choice, and this game's database starts
with the Hero: the state the ROM is left in is the same, and the ports'
`test_boot.py` boots the two games that start empty.

A Blurred Line's, in the ports, until 2026-11-29, where the two cases had
the cartridge `test-special` so that the one that gets played would not
change.
"""

import pytest
from PIL import ImageChops

from rm2k_snes_harness import core_name, golden

from play import (cursor_to, forget_saves, load, menu_row, playing,
                  screen_opened, tap)

# After `party-empty-enters`' one-second wait, with room to spare.
AFTER_JOINING = 120


def no_graphic(sess):
    """Whether the hero has nothing to be drawn with: the bank of the
    pointer to their poses, which `pick_hero_graphic` leaves at zero with
    the empty party."""
    return sess.console.ram(sess._ram("hero_poses") + 2, 1)[0] == 0


def emptied(core, case="party-empty", ticks=20):
    sess = playing(core, case)
    sess.run(ticks)
    return sess


def open_the_pause_menu(sess):
    for _ in range(6):
        tap(sess, "b")
        if screen_opened(sess):
            break
    sess.screen_up()


def test_with_nobody_the_hero_has_no_graphic(core):
    sess = emptied(core)
    assert sess.word("party_n") == 0, "the case did not empty the party"
    assert no_graphic(sess), "with the empty party the hero has something to be drawn with"


def test_with_nobody_the_hero_walks(core):
    """RM2k does not ask about the party to move the hero."""
    sess = emptied(core)
    x = sess.word("hero_x")
    sess.run(40, holding=("left",))
    assert sess.word("hero_x") < x, "with the empty party the hero did not move"


def test_someone_joins_and_is_drawn(core):
    """Wren joins an empty party and the hero appears with her graphic, in
    the same place, and nothing else on the screen changes: what differs
    fits in one character's sprite."""
    before = emptied(core, ticks=AFTER_JOINING).image().convert("RGB")
    joins = emptied(core, "party-empty-enters", AFTER_JOINING)
    assert joins.party() == [11]
    assert not no_graphic(joins), "Wren joined and the hero has no graphic"
    box = ImageChops.difference(before, joins.image().convert("RGB")).getbbox()
    assert box is not None, "Wren joined and is not seen"
    assert box[2] - box[0] <= 24 and box[3] - box[1] <= 32, (
        "more than one character's sprite changed: %s" % (box,))


def test_the_menu_with_nobody(core):
    """The menu without rows, with Item, Skill and Equip greyed out, as
    `Scene_Menu` with `GetActors().empty()`; A on Item and on Equip opens
    nothing."""
    sess = emptied(core)
    open_the_pause_menu(sess)
    golden("menu-party-empty", sess.image(), core)
    for row in (0, 2):
        cursor_to(sess, row, "pause menu")
        sess.console.run(10)
        before = sess.image().convert("RGB")
        tap(sess, "a")
        sess.console.run(40)
        assert ImageChops.difference(before, sess.image().convert("RGB")).getbbox() is None, (
            "A on row %d with the empty party changed the screen" % row)


def test_save_and_load_with_nobody(core):
    """The game is saved with the empty party, and comes back empty."""
    if core_name(core) == "bsnes":
        pytest.skip("bsnes keeps the SRAM between tests and does not let it be cleared")
    sess = emptied(core)
    try:
        open_the_pause_menu(sess)
        cursor_to(sess, menu_row(sess, "MENU_SAVE"), "pause menu")
        tap(sess, "a")
        sess.console.run(30)
        tap(sess, "a")
        sess.console.run(30)
        tap(sess, "b")
        sess.until_control()
        load(sess)
        assert sess.word("party_n") == 0, "the save came back with someone"
        assert no_graphic(sess)
    finally:
        forget_saves(sess)
