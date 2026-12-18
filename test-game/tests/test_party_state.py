"""What a page changes of the party that no pixel shows: the inventory, the
gold, an actor's CharSet, the equipment and the skills, each from the
tester's "Party" on the workshop, map 24, and each through a saved game.

* `inventory` gives three of item 151 and one more (4); 120 of item 90,
  which caps at 99; and two of item 170 and takes five away, which caps
  at 0: `Game_Party::AddItem`.
* `gold` adds 100, adds a variable at 40 and subtracts one at 15, noting
  the gold in variables 2267 and 2269, and adds a variable at -25, which
  in RM2k subtracts: `OperateValue` gives it the sign and `GainGold` adds
  with sign. Then the branch on gold, whose two comparisons are not one
  the negation of the other —on equality both hold—: `>= 100` (2271),
  `<= 100` (2272) and `>= 101` (2273). And the clamp: 500 off 100 leaves
  0 (2274), and twice 999999 leaves 999999, read from RAM: a variable
  holds sixteen bits, the book's divergence "Variables saturate at sixteen
  bits".
* `sprite-actor-crosses` gives the Hero, actor 1, the Still's CharSet with
  `ChangeSpriteAssociation` and teleports to the garden, map 2: the CharSet
  is the actor's, as in RM2k, and a new map does not take it back, unlike
  the route's `ChangeGraphic` on the hero, which lives in the map's sprite
  bank. A Blurred Line's car chase is that: the command, and a teleport.
* `sprite-actor-blank` gives him Nobody's, a CharSet without an opaque
  pixel, and teleports to the garden: the hero is not drawn, there nor
  before, as in RM2k. The Longing Ribbon hides its heroine through its
  intro that way; until 2026-12-17 she was drawn with the database's.
* `equipment-and-skills` takes Fen's Sword off —actor 13, in no party—,
  which goes back to the inventory (2278), puts it back on, which takes it
  from there (2279), and takes it off again with 99 Swords carried, which
  stay 99 (2280): `Game_Actor::ChangeEquipment`. Then he learns Ember and
  forgets Spark, and the branch asks (2281, 2282).
* `unequip-everything` dresses Fen in a Quilted Coat and Wading Boots over
  his Sword and takes everything off at once, `ChangeEquipment`'s slot 5:
  `RemoveWholeEquipment`, the five slots one after another, each back to
  the inventory. Vampires Dawn's Grab, map 61, starts its scene with it,
  and until 2026-12-13 that page did not compile.
* `shield-over-two-hands` gives Wren, actor 11, the two-handed Boar Spear
  and then the Pot Lid: the lid goes on and the spear back to the bag
  (2201 to 2203), the end of `Game_Actor::ChangeEquipment`. Then the
  one-handed Hunting Knife, the lid off and on again: the knife stays
  (2204 to 2206). Until 2026-12-15 a shield equipped by a page did not
  compile, because what it does depends on what the actor holds.

Each is saved with the pause menu once the page is over, the WRAM dirtied
—snes9x's reset does not clear it, so without that a value would survive
on its own, which is how A Blurred Line's test of the actor's CharSet went
green the first time with the save's line removed— and loaded from the
title.

They came from A Blurred Line's suite, in the ports, on 2026-11-30, where
they were `test_items.py`, `test_gold.py`, `test_sprite_actor.py` and
`test_equipment_and_skills.py`, run on its maps 5 and 6.
"""

import pytest

from rm2k_snes_harness import core_name

import sheet
from play import boot, forget_saves, load, playing, save_through_the_menu

# `Game_Party::AddItem`'s cap, `MaxItemValue()`, and `MaxGoldValue()`.
ITEM_MAX = 99
GOLD_MAX = 999999
HERO, FEN = 1, 13
SWORD = 1
KNIFE, LID = 281, 283
COAT, BOOTS = 305, 308


def item(sess, number):
    return sess.console.ram(sess.symbol("FAR_ITEMS") + number, 1)[0]


def gold(sess):
    b = sess.console.ram(sess.symbol("gold"), 3)
    return b[0] | b[1] << 8 | b[2] << 16


def actor_graphic(sess, actor):
    return sess.console.ram(sess.symbol("FAR_ACTOR_GFX") + actor, 1)[0]


def weapon(sess, actor):
    w = sess.console.ram(sess.symbol("FAR_EQUIPMENT") + actor * 10, 2)
    return w[0] | w[1] << 8


def skill_bits(sess):
    return bytes(sess.console.ram(sess.symbol("FAR_SKILL"),
                                  sess.symbol("SKILL_BYTES")))


def done(core, case):
    sess = playing(core, case)
    sess.until("the page over", lambda: sess.switch(1401), 600)
    return sess


def saved_and_loaded(sess, dirty):
    """Saved with the pause menu once the player has control, `dirty`
    run on the WRAM, and the game loaded: the session after it."""
    sess.until_control()
    save_through_the_menu(sess)
    dirty()
    load(sess)
    return sess


def test_starts_with_no_gold_and_no_actor_changed(core):
    """The reset leaves the gold at zero and every actor at
    `ACTOR_GFX_NONE`. Neither is a formality: with far RAM at zero, which
    is how `clear_variables` leaves everything further down, each actor
    would start with "graphic 0 of the map's table", and the hero would be
    drawn with anything from the first frame. `actor_gfx_clear` prevents
    it."""
    sess = boot(core)
    assert gold(sess) == 0, "the gold starts with garbage from RAM"
    assert sess.symbol("GOLD_MAX") == GOLD_MAX, \
        "the cap the ROM carries is not that of `MaxGoldValue()`"
    none = sess.symbol("ACTOR_GFX_NONE")
    changed = [a for a in range(sess.symbol("ACTORS_N"))
               if actor_graphic(sess, a) != none]
    assert not changed, "actors %s started with a graphic set" % changed


def test_adding_and_removing_items_caps_like_rm2k(core):
    sess = done(core, "inventory")
    assert (item(sess, 151), item(sess, 90), item(sess, 170),
            item(sess, 200)) == (4, ITEM_MAX, 0, 0)


def test_the_gold_by_variable_its_branch_and_its_clamp(core):
    sess = done(core, "gold")
    seen = {n: sess.variable(n) for n in (2267, 2269, 2271, 2272, 2273, 2274)}
    assert seen == {2267: 140, 2269: 125, 2271: 1, 2272: 1, 2273: 0,
                    2274: 0}, seen
    assert gold(sess) == GOLD_MAX


def test_an_actors_charset_crosses_the_teleport(core):
    sess = done(core, "sprite-actor-crosses")
    assert sess.map_() == 2
    assert actor_graphic(sess, HERO) != sess.symbol("ACTOR_GFX_NONE"), (
        "the Hero's CharSet was lost when changing map")


def test_an_empty_charset_hides_the_hero(core):
    sess = done(core, "sprite-actor-blank")
    sess.until_control()
    assert sess.map_() == 2
    # Where `place_hero` reads his poses from: nowhere, so he is not drawn.
    assert sess.console.ram(sess.symbol("hero_poses"), 3)[2] == 0
    if core_name(core) == "bsnes":
        return  # its libretro core exposes no VRAM, which `sheet` reads
    own = [at for direction in range(4) for column in range(3)
           for at in sheet.shows(sess, ("People1", 2), direction, column)]
    assert not own, "the hero shows the database's CharSet at %s" % own


def test_equipment_and_skills(core):
    sess = done(core, "equipment-and-skills")
    seen = {n: sess.variable(n) for n in range(2278, 2283)}
    assert seen == {2278: 1, 2279: 0, 2280: ITEM_MAX, 2281: 1, 2282: 0}, seen
    assert weapon(sess, FEN) == 0, "Fen still wears the Sword"


def test_a_shield_takes_a_two_handed_weapon_off(core):
    sess = done(core, "shield-over-two-hands")
    seen = {n: sess.variable(n) for n in range(2201, 2207)}
    assert seen == {2201: 0, 2202: LID, 2203: 1,
                    2204: KNIFE, 2205: LID, 2206: 0}, seen


def test_unequip_everything(core):
    sess = done(core, "unequip-everything")
    worn = sess.console.ram(sess.symbol("FAR_EQUIPMENT") + FEN * 10, 10)
    assert bytes(worn) == bytes(10), f"Fen still wears something: {list(worn)}"
    assert [item(sess, n) for n in (SWORD, COAT, BOOTS)] == [1, 1, 1], (
        "what he wore did not go back to the inventory")


@pytest.mark.parametrize("case", ("inventory", "gold", "sprite-actor-crosses",
                                  "equipment-and-skills"))
def test_it_travels_in_the_saved_game(core, case):
    sess = done(core, case)
    try:
        if case == "inventory":
            before = [item(sess, n) for n in (151, 90, 170)]

            def dirty():
                sess.console.write_ram(sess.symbol("FAR_ITEMS") + 151, [7])

            saved_and_loaded(sess, dirty)
            assert [item(sess, n) for n in (151, 90, 170)] == before
        elif case == "gold":
            saved_and_loaded(sess, lambda: sess.console.write_ram(
                sess.symbol("gold"), [7, 0, 0]))
            assert gold(sess) == GOLD_MAX, "the gold did not come back from SRAM"
        elif case == "sprite-actor-crosses":
            graphic = actor_graphic(sess, HERO)
            saved_and_loaded(sess, lambda: sess.console.write_ram(
                sess.symbol("FAR_ACTOR_GFX") + HERO,
                [sess.symbol("ACTOR_GFX_NONE")]))
            assert actor_graphic(sess, HERO) == graphic, (
                "the Hero's CharSet did not survive the reset: the saved game "
                "does not carry it")
        else:
            bits = skill_bits(sess)
            dirtied = bytes(b ^ 0xFF for b in bits)

            def dirty():
                sess.console.write_ram(sess.symbol("FAR_SKILL"), dirtied)
                sess.console.write_ram(
                    sess.symbol("FAR_EQUIPMENT") + FEN * 10, [SWORD, 0])

            saved_and_loaded(sess, dirty)
            assert skill_bits(sess) == bits, "what is known did not come back"
            assert weapon(sess, FEN) == 0, "Fen's Sword came back from nowhere"
    finally:
        forget_saves(sess)
