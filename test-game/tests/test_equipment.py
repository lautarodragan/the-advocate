"""The equipment at the camp: who to equip, on the menu itself, and Wren's
`Scene_Equip` screen, pixel by pixel against their goldens, frame by frame,
and what equipping changes in RAM, by RM2k's rule.

Wren starts wearing her Leather Vest —the database's initial equipment,
copied to `FAR_EQUIPMENT` at reset— and, when she joins, hands over two
Hunting Knives, a two-handed Boar Spear, a Pot Lid, a Straw Hat and a
Scout's Cloak, all hers alone. The Cloak instead of the Vest lowers her
defence and raises her agility, and leaves her attack as it was: the three
colours of `GetNewParameterColor` at once.

All in hardware frames: with the menu open `ticks` does not advance.

A Blurred Line's `test_menu_equipment_drawing.py`,
`test_menu_equipment_frames_drawing.py` and the equipment half of its
`test_menu_golden.py`, in the ports, until 2026-11-30, where Talan's
inventory came from a test page. Emily's weapons with the busiest list
stay there: the busiest list is that game's measure of its own items.
"""

import pytest

from rm2k_snes_harness import core_name, golden

from play import (CAMP_LANDING, TITLE_HEADROOM, cursor_to, forget_saves, load,
                  open_the_pause_menu, save_at_the_camp, step, with_the_stores)
from screens import compare, press, settle, transition, whole

WREN = 11
KNIFE, SPEAR, POT_LID, STRAW_HAT, VEST, CLOAK = 281, 282, 283, 284, 285, 286
# The five slots, in `FAR_EQUIPMENT`'s order.
WEAPON, SHIELD, ARMOR, HELMET = range(4)
# Wren as she joins: the Vest on, and what she hands over.
WORN = [0, 0, VEST, 0, 0]
HANDED = {KNIFE: 2, SPEAR: 1, POT_LID: 1, STRAW_HAT: 1, CLOAK: 1}
TWO_HANDED = {SPEAR}


def equipment(sess, actor):
    """The actor's five slots, from `FAR_EQUIPMENT`."""
    at = (sess.symbol("FAR_EQUIPMENT") & 0x1FFFF) + actor * 10
    data = sess.console.ram(at, 10)
    return [data[2 * r] | (data[2 * r + 1] << 8) for r in range(5)]


def count(sess, number):
    return sess.console.ram((sess.symbol("far_items") & 0x1FFFF) + number, 1)[0]


def change_equipment(worn, inventory, slot, item):
    """`Game_Actor::ChangeEquipment` over `worn` and `inventory`: what the
    slot had goes back, the new one comes out; a two-handed weapon removes
    the shield, and a shield removes a two-handed weapon. `item` 0 is
    unequipping the slot. easyrpg-player's, and the ROM's
    `equip_change`."""
    def remove(where):
        if worn[where]:
            inventory[worn[where]] = inventory.get(worn[where], 0) + 1
            worn[where] = 0

    remove(slot)
    if item:
        inventory[item] = inventory.get(item, 0) - 1
        worn[slot] = item
        if slot == WEAPON and item in TWO_HANDED:
            remove(SHIELD)
        if slot == SHIELD and worn[WEAPON] in TWO_HANDED:
            remove(WEAPON)


def the_campers(core):
    """The campers joined, the barrel opened: below the landing."""
    return with_the_stores(core, campers=True)


def to_who(sess):
    """B, down to Equip, and A: the bar on the party's first row."""
    open_the_pause_menu(sess)
    cursor_to(sess, 2, "pause menu")
    press(sess, "a", TITLE_HEADROOM)
    return sess


def enter(sess):
    """From the map to Wren's equipment screen, settled."""
    to_who(sess)
    press(sess, "down")
    press(sess, "a", TITLE_HEADROOM)
    assert sess.byte("comp_char") == WREN, "the equipment is not Wren's"
    settle(sess)
    return sess


def test_who_to_equip_is_chosen_in_the_menu(core):
    """`Scene_Menu` with Equip: A leaves the menu as it is, with the cursor
    on the command, and puts the bar on the first of the party; down moves
    it, up from the first wraps to the last, B goes back to the commands
    without a bar, and A opens the equipment of the one under the bar. On
    coming back, the cursor is on Equip."""
    sess = to_who(the_campers(core))
    compare(sess, "menu-a-who", core, "the bar on the Hero")
    press(sess, "down")
    compare(sess, "menu-a-who-2", core, "the bar on Wren")
    press(sess, "up")
    press(sess, "up")                   # from the first, it wraps around
    compare(sess, "menu-a-who-3", core, "the bar wrapped around to Bartholomew")
    press(sess, "b", TITLE_HEADROOM)
    compare(sess, "menu-cursor-2", core, "the menu on Equip, without a bar")
    assert sess.byte("menu_open"), "B in the choice closed the menu"
    press(sess, "a", TITLE_HEADROOM)    # it starts again on the first
    compare(sess, "menu-a-who", core, "the bar on the Hero again")
    press(sess, "down")
    press(sess, "a", TITLE_HEADROOM)
    assert sess.byte("comp_char") == WREN, "the equipment is not Wren's"
    compare(sess, "equipment", core, "Wren's equipment, as she joins")
    press(sess, "b", TITLE_HEADROOM)
    compare(sess, "menu-cursor-2", core, "the menu on Equip, back from it")


def test_starts_with_the_initial_equipment(core):
    sess = the_campers(core)
    assert equipment(sess, WREN) == WORN
    for item, n in HANDED.items():
        assert count(sess, item) == n, "Wren handed over %d of %d" % (count(sess, item), item)


def test_equip_from_the_menu(core):
    """Wren's slots, the weapon list with what would result, and a knife
    taken: it leaves the inventory and stays in RAM."""
    sess = enter(the_campers(core))
    worn, inv = list(WORN), dict(HANDED)
    compare(sess, "equipment-wren-slot-0", core, "Wren's equipment")
    press(sess, "a", 10)
    compare(sess, "equipment-wren-list-0-0", core, "the weapon list")
    press(sess, "a", 10)                # the knife
    change_equipment(worn, inv, WEAPON, KNIFE)
    assert equipment(sess, WREN) == worn
    assert count(sess, KNIFE) == inv[KNIFE] == 1
    compare(sess, "equipment-worn", core, "Wren with a knife")


def test_the_two_handed_spear_removes_the_shield(core):
    """With the Pot Lid on, putting on the spear returns it."""
    sess = enter(the_campers(core))
    press(sess, "down")                 # the shield
    press(sess, "a", 10)
    press(sess, "a", 10)                # the Pot Lid, alone in its list
    assert equipment(sess, WREN)[SHIELD] == POT_LID
    assert count(sess, POT_LID) == 0
    press(sess, "up")                   # the weapon
    press(sess, "a", 10)
    press(sess, "down")                 # the spear, second in the list
    worn, inv = list(WORN), dict(HANDED)
    change_equipment(worn, inv, SHIELD, POT_LID)
    compare(sess, "equipment-spear", core, "the weapon list, on the spear")
    press(sess, "a", 10)
    change_equipment(worn, inv, WEAPON, SPEAR)
    assert worn[:2] == [SPEAR, 0]
    assert equipment(sess, WREN) == worn
    assert count(sess, POT_LID) == inv[POT_LID] == 1, (
        "the Pot Lid did not go back to the inventory")
    assert count(sess, SPEAR) == inv[SPEAR] == 0


def test_the_empty_line_removes_what_is_worn(core):
    """The armour list is the Cloak and the empty line: the empty line
    returns the Vest to the inventory."""
    sess = enter(the_campers(core))
    press(sess, "down")
    press(sess, "down")                 # the armour
    press(sess, "a", 10)
    press(sess, "down")                 # the empty line, under the Cloak
    press(sess, "a", 10)
    assert equipment(sess, WREN)[ARMOR] == 0
    assert count(sess, VEST) == 1


@pytest.mark.parametrize("name,slot", (("equipment-rises-low", ARMOR),
                                       ("equipment-rises", HELMET)))
def test_what_would_result_in_its_colour(core, name, slot):
    """The value that would result, in the colour that says whether it
    rises, falls or stays: the Cloak for the Vest lowers the defence,
    raises the agility and leaves the attack; the Straw Hat, on an empty
    head, raises the defence alone."""
    sess = enter(the_campers(core))
    for _ in range(slot):
        press(sess, "down")
    press(sess, "a", 10)
    compare(sess, name, core, "the list of slot %d on its first" % slot)


def test_the_map_after_the_equipment(core):
    """Three B, out of the three levels of the menu: the camp."""
    sess = enter(the_campers(core))
    press(sess, "a", 10)
    for frames in (TITLE_HEADROOM, TITLE_HEADROOM, 60):
        press(sess, "b", frames)
    assert not sess.byte("menu_open")
    golden("equipment-returns", sess.image(), core)


def test_the_equipment_travels_in_the_save(core):
    """A knife taken, saved at the save point and loaded from the title."""
    if core_name(core) == "bsnes":
        pytest.skip("bsnes keeps the SRAM between tests and does not let it be cleared")
    sess = enter(the_campers(core))
    try:
        press(sess, "a", 10)
        press(sess, "a", 10)            # the knife, back on the slots
        for frames in (TITLE_HEADROOM, 60):
            press(sess, "b", frames)
        step(sess, "up")
        sess.walk_until_blocked("right")
        assert sess.cell() == CAMP_LANDING
        save_at_the_camp(sess, 0)
        load(sess, 0)
        assert equipment(sess, WREN)[WEAPON] == KNIFE, (
            "the equipment did not come back from SRAM")
    finally:
        forget_saves(sess)


# --- frame by frame ----------------------------------------------------------

# Each transition in the order they are played, from Wren's screen with the
# cursor on the weapon: its name, the button, the screen after —the slot,
# and with a list the row chosen— and in how many frames it is whole,
# counted from the press. Measured on 2026-11-30 in snes9x and bsnes, which
# give the same. They are ceilings: a change that makes a screen arrive
# later is a regression, and one that makes it earlier lowers them.
#
# From taro, on 2026-11-17, playing A Blurred Line on Mesen: choosing a slot
# the bar went to the first row at once and the slots' list stayed up some
# frames under it; going back, the same for longer. The text arrives some
# frames after the cursor and the bar did not wait for it.
TRANSITIONS = (
    # Weapon to shield: both empty, only the bar moves.
    ("slots-down-to-empty", "down", (1,), 1),
    # Shield to armour: the Vest's description.
    ("slots-down-to-item", "down", (2,), 5),
    ("slots-up-to-empty", "up", (1,), 2),
    ("slots-up", "up", (0,), 1),
    # The weapon list: the knives, the spear and the empty line.
    ("choose-weapon", "a", (0, 0), 9),
    ("list-down", "down", (0, 1), 5),
    ("list-down-to-empty", "down", (0, 2), 5),
    ("list-up", "up", (0, 1), 5),
    ("back-from-weapon", "b", (0,), 8),
    ("slots-down-again", "down", (1,), 1),
    ("slots-down-to-item-again", "down", (2,), 5),
    # The armour list: the Cloak and the empty line.
    ("choose-body", "a", (2, 0), 8),
    ("back-from-body", "b", (2,), 10),
)
WATCH = 30
STAYS = 4


def golden_of(state):
    if len(state) == 1:
        return "equipment-wren-slot-%d" % state
    return "equipment-wren-list-%d-%d" % state


def play(core):
    """Every transition, in order: (name, cap, what each frame showed), the
    screens after held to their goldens."""
    sess = enter(the_campers(core))
    return [(name, cap, transition(sess, button, WATCH, STAYS,
                                   after=golden_of(after), core=core))
            for name, button, after, cap in TRANSITIONS]


def test_every_frame_is_the_screen_before_or_after(core):
    """Every frame after the press is the whole screen before it or the
    whole screen after it: the bar on the row it goes to only with the
    text that goes with it, and the description with them."""
    wrong = ["%s: %s" % (name, seen) for name, _, seen in play(core)
             if not whole(seen, STAYS)]
    assert not wrong, (
        "frame by frame —before, after, or how many pixels a frame differs "
        "from the after one—: %s" % "; ".join(wrong))


def test_how_many_frames_each_transition_takes(core):
    """The after screen whole in `TRANSITIONS`' frames at most."""
    late = ["%s in %s, not %d" % (name, arrival, cap)
            for name, cap, arrival in ((name, cap, seen.index("after")
                                        if "after" in seen else "none")
                                       for name, cap, seen in play(core))
            if arrival == "none" or arrival > cap]
    assert not late, "these arrived late: %s" % "; ".join(late)
